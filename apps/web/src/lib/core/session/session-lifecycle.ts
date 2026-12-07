import { preferencesService } from "../preferences/preferences.svelte";

export interface SessionResetTarget {
  reset: () => void;
}

export interface SessionTeardownOptions {
  academicContext?: SessionResetTarget;
  effectiveContext?: SessionResetTarget;
  orgContext?: SessionResetTarget;
  systemStore?: SessionResetTarget;
  workflowInbox?: SessionResetTarget;
  clearQueryCache?: () => void;
}

/**
 * Centralized coordinator for authentication, account switching,
 * organization switching, and session expiration cleanup.
 */
export class SessionLifecycleCoordinator {
  private currentUserId = "";
  private currentOrgId = "";

  get userId(): string {
    return this.currentUserId;
  }

  get orgId(): string {
    return this.currentOrgId;
  }

  bindSession(
    userId: string,
    orgId = "",
    onAccountOrOrgSwitch?: {
      onAccountSwitch?: () => void;
      onOrgSwitch?: () => void;
    },
  ): void {
    const prevUser = this.currentUserId;
    const prevOrg = this.currentOrgId;

    if (prevUser && userId && prevUser !== userId) {
      preferencesService.clearUserMemoryCache();
      onAccountOrOrgSwitch?.onAccountSwitch?.();
    } else if (prevOrg && orgId && prevOrg !== orgId) {
      onAccountOrOrgSwitch?.onOrgSwitch?.();
    }

    this.currentUserId = userId;
    this.currentOrgId = orgId;
    preferencesService.bindScope(userId, orgId);
  }

  teardownUserSession(targets: SessionTeardownOptions = {}): void {
    this.currentUserId = "";
    this.currentOrgId = "";
    preferencesService.clearUserMemoryCache();
    targets.effectiveContext?.reset();
    targets.academicContext?.reset();
    targets.orgContext?.reset();
    targets.systemStore?.reset();
    targets.workflowInbox?.reset();
    targets.clearQueryCache?.();
  }
}

export const sessionLifecycle = new SessionLifecycleCoordinator();
