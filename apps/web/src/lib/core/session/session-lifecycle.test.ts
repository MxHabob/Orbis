import { describe, expect, it } from "bun:test";
import { SessionLifecycleCoordinator } from "./session-lifecycle";

describe("SessionLifecycleCoordinator", () => {
  it("detects account switches and org switches and tears down all registered contexts on logout", () => {
    const lifecycle = new SessionLifecycleCoordinator();
    let accountSwitches = 0;
    let orgSwitches = 0;
    let resetCalls = 0;
    let queryCleared = false;

    lifecycle.bindSession("user-1", "org-1", {
      onAccountSwitch: () => {
        accountSwitches += 1;
      },
      onOrgSwitch: () => {
        orgSwitches += 1;
      },
    });
    expect(lifecycle.userId).toBe("user-1");
    expect(lifecycle.orgId).toBe("org-1");

    lifecycle.bindSession("user-1", "org-2", {
      onAccountSwitch: () => {
        accountSwitches += 1;
      },
      onOrgSwitch: () => {
        orgSwitches += 1;
      },
    });
    expect(orgSwitches).toBe(1);
    expect(accountSwitches).toBe(0);

    lifecycle.bindSession("user-2", "org-2", {
      onAccountSwitch: () => {
        accountSwitches += 1;
      },
      onOrgSwitch: () => {
        orgSwitches += 1;
      },
    });
    expect(accountSwitches).toBe(1);

    const target = {
      reset: () => {
        resetCalls += 1;
      },
    };
    lifecycle.teardownUserSession({
      academicContext: target,
      effectiveContext: target,
      orgContext: target,
      systemStore: target,
      workflowInbox: target,
      clearQueryCache: () => {
        queryCleared = true;
      },
    });

    expect(resetCalls).toBe(5);
    expect(queryCleared).toBe(true);
    expect(lifecycle.userId).toBe("");
    expect(lifecycle.orgId).toBe("");
  });
});
