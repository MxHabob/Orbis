import { ministryApi, getAuthToken, setAuthToken } from "#lib/api/ministry";
import type { AuthStatus, MinistryUser } from "#lib/types";

class AuthStore {
  user = $state<MinistryUser | null>(null);
  status = $state<AuthStatus | null>(null);
  ready = $state(false);

  get isAuthenticated(): boolean {
    return !!this.user;
  }

  get canManageUsers(): boolean {
    return this.user?.role === "office_director";
  }

  get canManageSettings(): boolean {
    return this.user?.role === "office_director";
  }

  get canManageSchools(): boolean {
    return (
      this.user?.role === "office_director" ||
      this.user?.role === "sync_officer"
    );
  }

  get canReviewBatches(): boolean {
    return (
      this.user?.role === "office_director" ||
      this.user?.role === "control_reviewer"
    );
  }

  get canViewAudit(): boolean {
    return (
      this.user?.role === "office_director" || this.user?.role === "auditor"
    );
  }

  async init() {
    try {
      this.status = await ministryApi.getAuthStatus();
      const token = getAuthToken();
      if (token) {
        try {
          this.user = await ministryApi.me();
        } catch {
          setAuthToken(null);
          this.user = null;
        }
      }
    } catch {
      this.status = null;
    } finally {
      this.ready = true;
    }
  }

  setSession(token: string, user: MinistryUser) {
    setAuthToken(token);
    this.user = user;
    if (this.status) {
      this.status = { ...this.status, needs_bootstrap: false };
    }
  }

  logout() {
    setAuthToken(null);
    this.user = null;
  }
}

export const authStore = new AuthStore();
