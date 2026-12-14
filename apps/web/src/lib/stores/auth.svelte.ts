// ── Auth Store ───────────────────────────────────────────────────────
// Svelte 5 Runes-based authentication state.

import { api } from "$lib/api/client";
import type {
  UserDto,
  EffectiveContextDto,
  LoginResponse,
  SessionMetadataDto,
} from "$lib/api/types";
import {
  extractErrorMessage,
  getConnectionScope,
  setRemoteSessionToken,
} from "$lib/api";
import { ApiRequestError } from "$lib/api/unified-client";
import { effectiveContext } from "./effective-context.svelte";
import { systemStore } from "./system.svelte";
import { workflowInbox } from "./workflow-inbox.svelte";
import { sessionManager } from "./session-manager.svelte";
import { sessionLifecycle } from "$lib/core/session/session-lifecycle";
import { preferencesService } from "$lib/core/preferences/preferences.svelte";
import { academicContext } from "./academic-context.svelte";
import { orgContext } from "./org-context.svelte";
import { tabsStore } from "./tabs.svelte";
import { entitlementsStore } from "./entitlements.svelte";

class AuthStore {
  user = $state<UserDto | null>(null);
  token = $state<string | null>(null);
  refreshToken = $state<string | null>(null);
  lastLoginIdentifier = $state<string | null>(null);
  staySignedIn = $state(true);
  mfaEnrollmentRequired = $state(false);
  isLoading = $state(false);
  error = $state<string | null>(null);

  isAuthenticated = $derived(!!this.token && !!this.user);
  orgId = $derived(this.user?.org_id ?? "");
  userId = $derived(this.user?.id ?? "");

  // Organization readiness integration
  isSetupComplete = $derived(
    systemStore.orgReadiness ? systemStore.isOperational : null,
  );
  needsSetup = $derived(this.isAuthenticated && !systemStore.isOperational);

  constructor() {
    sessionManager.configureLogoutCallback(async () => {
      await this.logout(false);
    });
  }

  async login(
    email: string,
    password: string,
    staySignedIn = true,
  ): Promise<LoginResponse> {
    this.isLoading = true;
    this.error = null;
    try {
      const res = await api.login({
        email,
        password,
        stay_signed_in: staySignedIn,
      });
      if (res.mfa_required) {
        this.lastLoginIdentifier = email.trim();
        this.staySignedIn = staySignedIn;
        return res;
      }
      if (!res.token) {
        throw new Error("The login response did not contain an access token.");
      }
      await this.setSession({
        token: res.token,
        refresh_token: res.refresh_token,
        user: res.user,
        effective_context: res.effective_context,
        session: res.session,
        mfa_enrollment_required: res.mfa_enrollment_required,
        identifier: email.trim(),
        stay_signed_in: staySignedIn,
      });
      return res;
    } catch (e) {
      this.error = extractErrorMessage(e);
      throw e;
    } finally {
      this.isLoading = false;
    }
  }

  async setSession(res: {
    token: string;
    refresh_token?: string | null;
    user: UserDto;
    effective_context?: EffectiveContextDto | null;
    session?: SessionMetadataDto | null;
    mfa_enrollment_required?: boolean;
    identifier?: string | null;
    stay_signed_in?: boolean;
  }) {
    const persistent =
      res.stay_signed_in ??
      (typeof sessionStorage !== "undefined"
        ? sessionStorage.getItem("orbis_stay_signed_in") !== "0"
        : true);
    const identifier =
      res.identifier?.trim() ||
      res.user.email ||
      this.lastLoginIdentifier ||
      null;

    this.user = res.user;
    this.token = res.token;
    if (res.refresh_token !== undefined) {
      this.refreshToken = res.refresh_token ?? null;
    }
    this.lastLoginIdentifier = identifier;
    this.staySignedIn = persistent;
    this.mfaEnrollmentRequired = Boolean(res.mfa_enrollment_required);
    this.error = null;
    this.restorePromise = null;

    if (typeof window !== "undefined") {
      const storage = persistent ? window.localStorage : window.sessionStorage;
      const other = persistent ? window.sessionStorage : window.localStorage;
      if (persistent) {
        window.sessionStorage.removeItem("orbis_stay_signed_in");
      } else {
        window.sessionStorage.setItem("orbis_stay_signed_in", "0");
      }
      for (const key of [
        "orbis_token",
        "orbis_refresh_token",
        "orbis_session_meta",
        "orbis_user",
        "orbis_login_identifier",
        "orbis_connection_scope",
      ]) {
        other.removeItem(key);
      }
      storage.setItem("orbis_token", res.token);
      if (res.refresh_token) {
        storage.setItem("orbis_refresh_token", res.refresh_token);
      }
      storage.setItem("orbis_user", JSON.stringify(res.user));
      if (identifier) {
        storage.setItem("orbis_login_identifier", identifier);
      }
      storage.setItem("orbis_connection_scope", getConnectionScope());
    }
    setRemoteSessionToken(res.token);
    if (res.effective_context) {
      effectiveContext.setEffectiveContext(res.effective_context);
    }
    sessionManager.start(res.session ?? null);
    sessionManager.broadcastTokenRefresh(
      res.token,
      res.refresh_token ?? this.refreshToken,
      res.session ?? null,
    );
    await systemStore.loadReadiness();
  }

  async logout(notifyTabs = true, skipServerCall = false) {
    sessionManager.stop();
    if (!skipServerCall && this.token) {
      try {
        await api.logout();
      } catch {
        // Ignore network/401 errors on logout
      }
    }
    sessionManager.stop();
    tabsStore.clearDrafts();
    entitlementsStore.reset();
    this.user = null;
    this.token = null;
    this.refreshToken = null;
    this.lastLoginIdentifier = null;
    this.staySignedIn = true;
    this.mfaEnrollmentRequired = false;
    this.restorePromise = null;
    sessionManager.stop();
    if (notifyTabs) {
      sessionManager.broadcastLogout();
    }
    sessionLifecycle.teardownUserSession({
      effectiveContext,
      academicContext,
      orgContext,
      systemStore,
      workflowInbox,
    });
    for (const store of [
      typeof localStorage !== "undefined" ? localStorage : null,
      typeof sessionStorage !== "undefined" ? sessionStorage : null,
    ]) {
      if (!store) continue;
      store.removeItem("orbis_token");
      store.removeItem("orbis_refresh_token");
      store.removeItem("orbis_session_meta");
      store.removeItem("orbis_user");
      store.removeItem("orbis_login_identifier");
      store.removeItem("orbis_connection_scope");
      store.removeItem("orbis_stay_signed_in");
    }
  }

  private restorePromise: Promise<void> | null = null;

  async restore() {
    if (this.restorePromise) {
      return this.restorePromise;
    }
    this.restorePromise = this._restore();
    return this.restorePromise;
  }

  private async _restore() {
    sessionManager.setBootstrapRestore(true);
    try {
      const storage =
        typeof sessionStorage !== "undefined" &&
        sessionStorage.getItem("orbis_token")
          ? sessionStorage
          : localStorage;
      const savedScope = storage.getItem("orbis_connection_scope");
      if (savedScope !== getConnectionScope()) {
        for (const s of [localStorage, sessionStorage]) {
          s.removeItem("orbis_token");
          s.removeItem("orbis_refresh_token");
          s.removeItem("orbis_session_meta");
          s.removeItem("orbis_user");
          s.removeItem("orbis_login_identifier");
          s.removeItem("orbis_connection_scope");
          s.removeItem("orbis_stay_signed_in");
        }
        return;
      }
      this.staySignedIn =
        sessionStorage.getItem("orbis_stay_signed_in") !== "0";
      const token = storage.getItem("orbis_token");
      const refreshToken = storage.getItem("orbis_refresh_token");
      const userStr = storage.getItem("orbis_user");
      const savedIdentifier = storage.getItem("orbis_login_identifier");
      if (token && userStr) {
        try {
          this.token = token;
          this.refreshToken = refreshToken;
          this.user = JSON.parse(userStr);
          if (this.user?.id) {
            preferencesService.bindScope(this.user.id, this.user.org_id ?? "");
          }
          this.lastLoginIdentifier =
            savedIdentifier || this.user?.email || null;
          setRemoteSessionToken(token);
          const res = await api.getSession();
          const latestToken =
            sessionStorage.getItem("orbis_token") ??
            localStorage.getItem("orbis_token");
          if (latestToken) {
            this.token = latestToken;
          }
          if (res?.user) {
            this.user = res.user;
            storage.setItem("orbis_user", JSON.stringify(res.user));
            if (res.effective_context) {
              effectiveContext.setEffectiveContext(res.effective_context);
            }
          }
          sessionManager.start(res?.session ?? null);
          await systemStore.loadReadiness();
        } catch (e) {
          console.warn("Session revalidation notice:", e);
          const errMessage = extractErrorMessage(e);
          if (
            (e instanceof ApiRequestError && e.status === 401) ||
            errMessage.toLowerCase().includes("unauthorized") ||
            errMessage.toLowerCase().includes("revoked") ||
            errMessage.toLowerCase().includes("invalid token")
          ) {
            this.token = null;
            this.refreshToken = null;
            this.user = null;
            this.lastLoginIdentifier = null;
            sessionManager.stop();
            for (const s of [localStorage, sessionStorage]) {
              s.removeItem("orbis_token");
              s.removeItem("orbis_refresh_token");
              s.removeItem("orbis_session_meta");
              s.removeItem("orbis_user");
              s.removeItem("orbis_login_identifier");
              s.removeItem("orbis_connection_scope");
              s.removeItem("orbis_stay_signed_in");
            }
            setRemoteSessionToken(null);
          }
        }
      }
    } catch {
      // Silently fail if localStorage is unavailable
    } finally {
      sessionManager.setBootstrapRestore(false);
    }
  }

  markSetupComplete() {
    // Reload readiness from the backend to get the authoritative state
    // instead of manually overriding the derived value.
    systemStore.loadReadiness();
  }
}

export const authStore = new AuthStore();
