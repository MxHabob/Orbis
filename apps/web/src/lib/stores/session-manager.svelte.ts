import {
  api,
  getConnectionScope,
  registerSessionRecoveryHandler,
  registerTokenUpdatedHandler,
  setRemoteSessionToken,
  type SessionMetadataDto,
} from "$lib/api";
import { ApiRequestError } from "$lib/api/unified-client";
import type { AuthRecoveryContext } from "@orbis/sdk";

const TOKEN_KEY = "orbis_token";
const REFRESH_TOKEN_KEY = "orbis_refresh_token";
const SESSION_META_KEY = "orbis_session_meta";
const STAY_SIGNED_IN_KEY = "orbis_stay_signed_in";
const CHANNEL_NAME = "orbis_auth_sync";

function isPersistentSession(): boolean {
  if (typeof sessionStorage !== "undefined") {
    if (sessionStorage.getItem(STAY_SIGNED_IN_KEY) === "0") return false;
  }
  return true;
}

function getActiveStorage(): Storage | null {
  if (typeof window === "undefined") return null;
  return isPersistentSession() ? window.localStorage : window.sessionStorage;
}

function readStoredAuthItem(key: string): string | null {
  if (typeof window === "undefined") return null;
  try {
    return (
      window.sessionStorage.getItem(key) ?? window.localStorage.getItem(key)
    );
  } catch {
    return null;
  }
}

function writeStoredAuthItem(key: string, value: string): void {
  if (typeof window === "undefined") return;
  try {
    getActiveStorage()?.setItem(key, value);
  } catch {
    // Ignore quota/storage errors
  }
}

const NON_REFRESHABLE_CODES = new Set([
  "SESSION_IDLE_EXPIRED",
  "SESSION_ABSOLUTE_EXPIRED",
  "SESSION_REVOKED",
  "TOKEN_REUSE_DETECTED",
  "SESSION_NOT_FOUND",
  "SESSION_INVALIDATED",
  "ACCOUNT_LOCKED",
  "ACCOUNT_SUSPENDED",
  "ACCOUNT_DELETED",
]);

type AuthSyncEvent =
  | {
      type: "TOKEN_REFRESHED";
      scope: string;
      token: string;
      refreshToken: string | null;
      session: SessionMetadataDto | null;
    }
  | { type: "SESSION_EXTENDED"; scope: string; session: SessionMetadataDto }
  | { type: "LOGOUT"; scope: string };

class SessionManager {
  session = $state<SessionMetadataDto | null>(null);
  warningVisible = $state(false);
  secondsRemaining = $state(0);
  expiryReason = $state<"idle" | "absolute" | null>(null);
  isExtending = $state(false);

  reauthRequired = $state(false);
  reauthReasonCode = $state<string | null>(null);
  reauthMessage = $state<string | null>(null);

  private clockOffsetMs = 0;
  private lastUserActivityAt = Date.now();
  private lastServerTouchAt = Date.now();
  private activityThrottleAt = 0;
  private monitorTimer: ReturnType<typeof setInterval> | null = null;
  private listenersAttached = false;
  private bootstrapRestore = false;
  private unsavedWorkKeys = new Set<string>();
  private channel: BroadcastChannel | null = null;
  private inFlightRefresh: Promise<string | null> | null = null;
  private pendingReauthWaiters: Array<(token: string | null) => void> = [];
  private onForceLogout: (() => Promise<void> | void) | null = null;

  constructor() {
    registerSessionRecoveryHandler((ctx) => this.recoverSession(ctx));
    registerTokenUpdatedHandler((token) => {
      if (token) {
        writeStoredAuthItem(TOKEN_KEY, token);
      }
    });
  }

  setBootstrapRestore(active: boolean): void {
    this.bootstrapRestore = active;
  }

  markUnsavedWork(key: string, dirty: boolean): void {
    if (dirty) {
      this.unsavedWorkKeys.add(key);
      this.lastUserActivityAt = Date.now();
    } else {
      this.unsavedWorkKeys.delete(key);
    }
  }

  get hasUnsavedWork(): boolean {
    return this.unsavedWorkKeys.size > 0;
  }

  configureLogoutCallback(cb: () => Promise<void> | void): void {
    this.onForceLogout = cb;
  }

  private get scope(): string {
    try {
      return getConnectionScope();
    } catch {
      return "default";
    }
  }

  start(meta: SessionMetadataDto | null | undefined): void {
    if (meta) {
      this.applySessionMetadata(meta);
    } else {
      try {
        const raw = readStoredAuthItem(SESSION_META_KEY);
        if (raw) {
          this.applySessionMetadata(JSON.parse(raw) as SessionMetadataDto);
        }
      } catch {
        // Ignore malformed cache
      }
    }
    this.attachListeners();
    this.ensureBroadcastChannel();
    if (this.monitorTimer === null && typeof window !== "undefined") {
      this.monitorTimer = setInterval(() => void this.tick(), 10_000);
    }
  }

  stop(): void {
    if (this.monitorTimer !== null) {
      clearInterval(this.monitorTimer);
      this.monitorTimer = null;
    }
    this.detachListeners();
    this.session = null;
    this.warningVisible = false;
    this.secondsRemaining = 0;
    this.expiryReason = null;
    this.reauthRequired = false;
    this.reauthReasonCode = null;
    this.reauthMessage = null;
    this.resolveReauthWaiters(null);
  }

  applySessionMetadata(meta: SessionMetadataDto | null): void {
    this.session = meta;
    if (!meta) {
      if (typeof localStorage !== "undefined") {
        localStorage.removeItem(SESSION_META_KEY);
      }
      if (typeof sessionStorage !== "undefined") {
        sessionStorage.removeItem(SESSION_META_KEY);
      }
      this.warningVisible = false;
      return;
    }
    const serverTime = Date.parse(meta.server_time);
    if (Number.isFinite(serverTime)) {
      this.clockOffsetMs = serverTime - Date.now();
    }
    this.lastServerTouchAt = Date.now();
    writeStoredAuthItem(SESSION_META_KEY, JSON.stringify(meta));
    this.evaluateDeadlines();
  }

  private serverNowMs(): number {
    return Date.now() + this.clockOffsetMs;
  }

  private handleUserActivity = (): void => {
    const now = Date.now();
    if (now - this.activityThrottleAt < 1000) return;
    this.activityThrottleAt = now;
    this.lastUserActivityAt = now;

    // If user starts typing while idle warning is visible (and absolute cap hasn't expired),
    // automatically extend the idle window smoothly.
    if (
      this.warningVisible &&
      this.expiryReason === "idle" &&
      !this.isExtending &&
      !this.reauthRequired
    ) {
      void this.extendSession();
    }
  };

  private handleVisibilityOrFocus = (): void => {
    if (
      typeof document !== "undefined" &&
      document.visibilityState === "hidden"
    ) {
      return;
    }
    this.lastUserActivityAt = Date.now();
    void this.tick();
  };

  private handleStorageSync = (event: StorageEvent): void => {
    if (!event.key) return;
    if (event.key === TOKEN_KEY) {
      if (!event.newValue) {
        void this.onForceLogout?.();
        return;
      }
      setRemoteSessionToken(event.newValue);
      if (this.reauthRequired) {
        const metaRaw = readStoredAuthItem(SESSION_META_KEY);
        const parsedMeta = metaRaw
          ? (JSON.parse(metaRaw) as SessionMetadataDto)
          : null;
        this.completeReauth(
          event.newValue,
          readStoredAuthItem(REFRESH_TOKEN_KEY),
          parsedMeta,
        );
      }
    } else if (event.key === SESSION_META_KEY && event.newValue) {
      try {
        this.applySessionMetadata(
          JSON.parse(event.newValue) as SessionMetadataDto,
        );
      } catch {
        // Ignore invalid storage payload
      }
    }
  };

  private attachListeners(): void {
    if (this.listenersAttached || typeof window === "undefined") return;
    const events = [
      "pointerdown",
      "keydown",
      "input",
      "scroll",
      "wheel",
      "touchstart",
    ];
    for (const ev of events) {
      window.addEventListener(ev, this.handleUserActivity, { passive: true });
    }
    window.addEventListener("focus", this.handleVisibilityOrFocus);
    window.addEventListener("online", this.handleVisibilityOrFocus);
    window.addEventListener("storage", this.handleStorageSync);
    if (typeof document !== "undefined") {
      document.addEventListener(
        "visibilitychange",
        this.handleVisibilityOrFocus,
      );
    }
    this.listenersAttached = true;
  }

  private detachListeners(): void {
    if (!this.listenersAttached || typeof window === "undefined") return;
    const events = [
      "pointerdown",
      "keydown",
      "input",
      "scroll",
      "wheel",
      "touchstart",
    ];
    for (const ev of events) {
      window.removeEventListener(ev, this.handleUserActivity);
    }
    window.removeEventListener("focus", this.handleVisibilityOrFocus);
    window.removeEventListener("online", this.handleVisibilityOrFocus);
    window.removeEventListener("storage", this.handleStorageSync);
    if (typeof document !== "undefined") {
      document.removeEventListener(
        "visibilitychange",
        this.handleVisibilityOrFocus,
      );
    }
    this.listenersAttached = false;
  }

  private ensureBroadcastChannel(): void {
    if (this.channel || typeof BroadcastChannel === "undefined") return;
    try {
      this.channel = new BroadcastChannel(CHANNEL_NAME);
      this.channel.onmessage = (event: MessageEvent<AuthSyncEvent>) => {
        const msg = event.data;
        if (!msg || msg.scope !== this.scope) return;
        if (msg.type === "TOKEN_REFRESHED") {
          setRemoteSessionToken(msg.token);
          if (typeof localStorage !== "undefined") {
            localStorage.setItem(TOKEN_KEY, msg.token);
            if (msg.refreshToken) {
              localStorage.setItem(REFRESH_TOKEN_KEY, msg.refreshToken);
            }
          }
          if (msg.session) {
            this.applySessionMetadata(msg.session);
          }
          if (this.reauthRequired) {
            this.completeReauth(msg.token, msg.refreshToken, msg.session);
          }
        } else if (msg.type === "SESSION_EXTENDED") {
          this.applySessionMetadata(msg.session);
        } else if (msg.type === "LOGOUT") {
          void this.onForceLogout?.();
        }
      };
    } catch {
      // BroadcastChannel unsupported
    }
  }

  broadcastTokenRefresh(
    token: string,
    refreshToken: string | null,
    session: SessionMetadataDto | null,
  ): void {
    this.ensureBroadcastChannel();
    this.channel?.postMessage({
      type: "TOKEN_REFRESHED",
      scope: this.scope,
      token,
      refreshToken,
      session,
    } satisfies AuthSyncEvent);
  }

  broadcastLogout(): void {
    this.ensureBroadcastChannel();
    this.channel?.postMessage({
      type: "LOGOUT",
      scope: this.scope,
    } satisfies AuthSyncEvent);
  }

  private evaluateDeadlines(): void {
    const meta = this.session;
    if (!meta || this.reauthRequired) {
      this.warningVisible = false;
      return;
    }
    const now = this.serverNowMs();
    const absMs = Date.parse(meta.absolute_expires_at) - now;
    const idleMs = meta.idle_expires_at
      ? Date.parse(meta.idle_expires_at) - now
      : Number.POSITIVE_INFINITY;

    const warnMs = Math.max(30, meta.warning_before_expiry_seconds) * 1000;
    const minMs = Math.min(absMs, idleMs);

    if (minMs <= 0) {
      this.warningVisible = false;
      this.secondsRemaining = 0;
      const code =
        absMs <= idleMs ? "SESSION_ABSOLUTE_EXPIRED" : "SESSION_IDLE_EXPIRED";
      this.openReauthModal(code, null);
      return;
    }

    if (minMs <= warnMs) {
      this.warningVisible = true;
      this.secondsRemaining = Math.max(1, Math.ceil(minMs / 1000));
      this.expiryReason = absMs <= idleMs ? "absolute" : "idle";
    } else {
      this.warningVisible = false;
      this.secondsRemaining = Math.ceil(minMs / 1000);
      this.expiryReason = null;
    }
  }

  private async tick(): Promise<void> {
    const meta = this.session;
    if (!meta || this.reauthRequired) return;

    const now = Date.now();
    const serverNow = this.serverNowMs();
    const accessMs = Date.parse(meta.expires_at) - serverNow;
    const idleMs = meta.idle_expires_at
      ? Date.parse(meta.idle_expires_at) - serverNow
      : Number.POSITIVE_INFINITY;
    const absMs = Date.parse(meta.absolute_expires_at) - serverNow;

    const userRecentlyActive = now - this.lastUserActivityAt < 120_000;

    // Proactively refresh the short-lived access token before expiry while user is active
    // or while idle window is still valid.
    if (accessMs <= 120_000 && absMs > 15_000 && idleMs > 15_000) {
      await this.silentRefresh();
      return;
    }

    // If user is actively interacting (e.g., typing grades in grid without saving yet),
    // keep the server idle clock alive silently!
    if (
      userRecentlyActive &&
      absMs > 30_000 &&
      now - this.lastServerTouchAt >= 60_000 &&
      (meta.idle_timeout_minutes > 0 ||
        idleMs <= Math.max(60, meta.warning_before_expiry_seconds) * 1000)
    ) {
      await this.extendSession(true);
      return;
    }

    this.evaluateDeadlines();
  }

  async extendSession(silent = false): Promise<boolean> {
    if (this.isExtending || this.reauthRequired) return false;
    this.isExtending = true;
    try {
      const updated = await api.heartbeatSession();
      this.applySessionMetadata(updated);
      this.ensureBroadcastChannel();
      this.channel?.postMessage({
        type: "SESSION_EXTENDED",
        scope: this.scope,
        session: updated,
      } satisfies AuthSyncEvent);
      return true;
    } catch {
      if (!silent) {
        const refreshed = await this.silentRefresh();
        return refreshed !== null;
      }
      return false;
    } finally {
      this.isExtending = false;
    }
  }

  async silentRefresh(): Promise<string | null> {
    if (this.inFlightRefresh) {
      return this.inFlightRefresh;
    }

    this.inFlightRefresh = (async () => {
      const execute = async (): Promise<string | null> => {
        const refreshToken = readStoredAuthItem(REFRESH_TOKEN_KEY);
        if (!refreshToken) return null;

        try {
          const res = await api.refreshSession(refreshToken);
          writeStoredAuthItem(TOKEN_KEY, res.token);
          writeStoredAuthItem(REFRESH_TOKEN_KEY, res.refresh_token);
          setRemoteSessionToken(res.token);
          this.applySessionMetadata(res.session);
          this.broadcastTokenRefresh(res.token, res.refresh_token, res.session);
          return res.token;
        } catch (err) {
          // Multi-tab grace handling (especially on plain HTTP LAN where navigator.locks may be unavailable)
          if (err instanceof ApiRequestError && err.status === 409) {
            await new Promise((resolve) => setTimeout(resolve, 150));
            const latestToken = readStoredAuthItem(TOKEN_KEY);
            const latestRefresh = readStoredAuthItem(REFRESH_TOKEN_KEY);
            if (
              latestToken &&
              latestRefresh &&
              latestRefresh !== refreshToken
            ) {
              setRemoteSessionToken(latestToken);
              return latestToken;
            }
          }
          return null;
        }
      };

      if (
        typeof navigator !== "undefined" &&
        "locks" in navigator &&
        typeof navigator.locks?.request === "function"
      ) {
        try {
          const preToken = readStoredAuthItem(TOKEN_KEY);
          return await navigator.locks.request(
            `orbis_refresh_lock:${this.scope}`,
            async () => {
              const currentToken = readStoredAuthItem(TOKEN_KEY);
              if (currentToken && preToken && currentToken !== preToken) {
                setRemoteSessionToken(currentToken);
                return currentToken;
              }
              return execute();
            },
          );
        } catch {
          return execute();
        }
      }

      return execute();
    })();

    try {
      return await this.inFlightRefresh;
    } finally {
      this.inFlightRefresh = null;
    }
  }

  async recoverSession(context: AuthRecoveryContext): Promise<string | null> {
    // Nothing to recover when there is no signed-in session (login, bootstrap, setup pages).
    if (!this.session && !readStoredAuthItem(TOKEN_KEY)) {
      return null;
    }
    const code = context.code;
    if (!code || !NON_REFRESHABLE_CODES.has(code)) {
      const refreshed = await this.silentRefresh();
      if (refreshed) return refreshed;
    }
    if (this.bootstrapRestore) {
      return null;
    }
    return this.requestInPlaceReauth(
      code ?? "SESSION_EXPIRED",
      context.message ?? null,
    );
  }

  openReauthModal(code: string | null, message: string | null): void {
    this.reauthRequired = true;
    this.reauthReasonCode = code;
    this.reauthMessage = message;
    this.warningVisible = false;
  }

  /** True only while the authenticated workspace layout (which renders ReauthModal) is mounted. */
  reauthHostMounted = false;

  requestInPlaceReauth(
    code: string | null,
    message: string | null,
  ): Promise<string | null> {
    // Outside the workspace there is no modal to answer the prompt; fail fast instead of hanging.
    if (!this.reauthHostMounted) return Promise.resolve(null);
    this.openReauthModal(code, message);
    return new Promise<string | null>((resolve) => {
      this.pendingReauthWaiters.push(resolve);
    });
  }

  completeReauth(
    token: string,
    refreshToken: string | null,
    session: SessionMetadataDto | null,
  ): void {
    this.reauthRequired = false;
    this.reauthReasonCode = null;
    this.reauthMessage = null;
    writeStoredAuthItem(TOKEN_KEY, token);
    if (refreshToken) {
      writeStoredAuthItem(REFRESH_TOKEN_KEY, refreshToken);
    }
    setRemoteSessionToken(token);
    if (session) {
      this.applySessionMetadata(session);
    }
    this.resolveReauthWaiters(token);
  }

  cancelReauthAndLogout(): void {
    this.reauthRequired = false;
    this.resolveReauthWaiters(null);
    void this.onForceLogout?.();
  }

  private resolveReauthWaiters(token: string | null): void {
    const waiters = this.pendingReauthWaiters.splice(0);
    for (const resolve of waiters) {
      resolve(token);
    }
  }
}

export const sessionManager = new SessionManager();
