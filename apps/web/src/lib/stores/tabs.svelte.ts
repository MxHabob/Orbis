import { goto } from "$app/navigation";
import { localizeHref } from "$lib/paraglide/runtime";
import * as m from "$lib/paraglide/messages";
import { confirmStore } from "./confirm.svelte";

export interface OpenTab {
  id: string;
  path: string;
  title: string;
  hasCustomTitle?: boolean;
  dirty?: boolean;
}

export interface TabGuardRegistration {
  isDirty: () => boolean;
  preserveDraftOnTabSwitch?: boolean;
  confirmLeave: () => Promise<boolean>;
  onDiscard?: () => void;
}

const MAX_TABS = 10;
const STORAGE_KEY = "orbis.shell.tabs.v1";

function createId(): string {
  return typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `tab_${Date.now()}_${Math.random().toString(36).slice(2, 7)}`;
}

class TabsStore {
  tabs = $state<OpenTab[]>([]);
  activeTabId = $state<string>("");
  canReopen = $state(false);
  private closedStack: OpenTab[] = [];
  private openNewOnNextSync = false;
  private pendingNavPath: string | null = null;
  private pendingNavKind: "new-tab" | "switch-tab" | "close-tab" | null = null;
  private hydratedOrgId = "";
  private activeGuard: { tabId: string; guard: TabGuardRegistration } | null =
    null;
  private drafts = new Map<string, unknown>();

  getOrCreateDraft<T>(tabId: string, create: () => T): T {
    if (!tabId) return create();
    if (!this.drafts.has(tabId)) this.drafts.set(tabId, create());
    return this.drafts.get(tabId) as T;
  }

  clearDraft(tabId: string) {
    this.drafts.delete(tabId);
  }

  clearDrafts() {
    for (const id of this.drafts.keys())
      this.setTabDirty(this.hydratedOrgId, id, false);
    this.drafts.clear();
  }

  private appendTab(tab: OpenTab) {
    const next = [...this.tabs];
    if (next.length >= MAX_TABS) {
      const index = next.findIndex((item) => !item.dirty);
      if (index >= 0) {
        this.clearDraft(next[index].id);
        next.splice(index, 1);
      }
    }
    this.tabs = [...next, tab];
  }

  private draftCleanupHandlers = new Map<string, () => void>();

  private persist(orgId: string) {
    if (typeof sessionStorage === "undefined" || !orgId) return;
    try {
      sessionStorage.setItem(
        `${STORAGE_KEY}:${orgId}`,
        JSON.stringify({ tabs: this.tabs, activeTabId: this.activeTabId }),
      );
    } catch {
      // Ignore storage quota errors
    }
  }

  private hydrate(orgId: string) {
    if (
      typeof sessionStorage === "undefined" ||
      !orgId ||
      this.hydratedOrgId === orgId
    ) {
      return;
    }
    this.clearDrafts();
    this.hydratedOrgId = orgId;
    try {
      const raw = sessionStorage.getItem(`${STORAGE_KEY}:${orgId}`);
      if (!raw) return;
      const parsed = JSON.parse(raw) as {
        tabs?: OpenTab[];
        activeTabId?: string;
      };
      if (Array.isArray(parsed.tabs) && parsed.tabs.length > 0) {
        this.tabs = parsed.tabs.slice(0, MAX_TABS);
        this.activeTabId =
          parsed.activeTabId &&
          this.tabs.some((t) => t.id === parsed.activeTabId)
            ? parsed.activeTabId
            : this.tabs[0].id;
      }
    } catch {
      // Ignore malformed state
    }
  }

  isTabSwitchInProgress(): boolean {
    return (
      this.pendingNavKind === "new-tab" || this.pendingNavKind === "switch-tab"
    );
  }

  registerGuard(tabId: string, guard: TabGuardRegistration): () => void {
    this.activeGuard = { tabId, guard };
    return () => {
      if (
        this.activeGuard?.tabId === tabId &&
        this.activeGuard.guard === guard
      ) {
        this.activeGuard = null;
      }
    };
  }

  registerDraftCleanup(tabId: string, cleanup: () => void): () => void {
    this.draftCleanupHandlers.set(tabId, cleanup);
    return () => {
      if (this.draftCleanupHandlers.get(tabId) === cleanup) {
        this.draftCleanupHandlers.delete(tabId);
      }
    };
  }

  setTabDirty(orgId: string, tabId: string, dirty: boolean) {
    if (!tabId) return;
    const idx = this.tabs.findIndex((t) => t.id === tabId);
    if (idx === -1) return;
    if (Boolean(this.tabs[idx].dirty) === dirty) return;
    this.tabs[idx] = { ...this.tabs[idx], dirty };
    if (orgId) this.persist(orgId);
  }

  markNextNavigationAsNewTab() {
    this.openNewOnNextSync = true;
    this.pendingNavKind = "new-tab";
  }

  syncRoute(orgId: string, path: string, title: string) {
    if (!orgId) return;
    this.hydrate(orgId);

    const normalizedPath = path || `/${orgId}`;
    const safeTitle = title || "Orbis";

    if (this.pendingNavPath !== null) {
      if (normalizedPath !== this.pendingNavPath) {
        return;
      }
      this.pendingNavPath = null;
      this.pendingNavKind = null;
    }

    if (this.tabs.length === 0 || this.openNewOnNextSync) {
      this.openNewOnNextSync = false;
      this.pendingNavKind = null;
      const existing = this.tabs.find((t) => t.path === normalizedPath);
      if (existing) {
        existing.title = safeTitle;
        this.activeTabId = existing.id;
        this.persist(orgId);
        return;
      }
      const tab: OpenTab = {
        id: createId(),
        path: normalizedPath,
        title: safeTitle,
      };
      this.appendTab(tab);
      this.activeTabId = tab.id;
      this.persist(orgId);
      return;
    }

    const activeIndex = this.tabs.findIndex((t) => t.id === this.activeTabId);
    if (activeIndex === -1) {
      const first = this.tabs[0];
      first.path = normalizedPath;
      first.title = safeTitle;
      first.hasCustomTitle = false;
      this.activeTabId = first.id;
      this.persist(orgId);
      return;
    }

    const current = this.tabs[activeIndex];
    const pathChanged = current.path !== normalizedPath;
    if (pathChanged) this.clearDraft(current.id);
    const shouldUpdateTitle =
      pathChanged || (!current.hasCustomTitle && current.title !== safeTitle);
    if (pathChanged || shouldUpdateTitle) {
      this.tabs[activeIndex] = {
        ...current,
        path: normalizedPath,
        title: safeTitle,
        hasCustomTitle: pathChanged ? false : current.hasCustomTitle,
      };
      this.persist(orgId);
    }
  }

  setRouteTitle(orgId: string, path: string, title: string) {
    if (!orgId || !path || !title) return;
    let changed = false;
    const nextTabs = this.tabs.map((tab) => {
      if (tab.path !== path) return tab;
      if (tab.title === title && tab.hasCustomTitle) return tab;
      changed = true;
      return { ...tab, title, hasCustomTitle: true };
    });
    if (changed) {
      this.tabs = nextTabs;
      this.persist(orgId);
    }
  }

  private async canSwitchAwayFromActiveTab(): Promise<boolean> {
    const reg = this.activeGuard;
    if (!reg || reg.tabId !== this.activeTabId) return true;
    if (!reg.guard.isDirty()) return true;
    if (reg.guard.preserveDraftOnTabSwitch) return true;
    return reg.guard.confirmLeave();
  }

  private async canCloseTab(orgId: string, tab: OpenTab): Promise<boolean> {
    if (
      tab.id === this.activeTabId &&
      this.activeGuard?.tabId === tab.id &&
      this.activeGuard.guard.isDirty()
    ) {
      return this.activeGuard.guard.confirmLeave();
    }
    if (!tab.dirty) return true;
    const confirmed = await confirmStore.prompt({
      title: m.common_unsaved_changes(),
      description: m.common_unsaved_changes_desc(),
      confirmText: m.common_unsaved_discard(),
      cancelText: m.common_unsaved_stay(),
      variant: "destructive",
      requireHold: false,
    });
    if (confirmed) {
      this.draftCleanupHandlers.get(tab.id)?.();
      this.setTabDirty(orgId, tab.id, false);
    }
    return confirmed;
  }

  private navigateToTab(
    targetPath: string,
    kind: "new-tab" | "switch-tab" | "close-tab",
  ) {
    this.pendingNavPath = targetPath;
    this.pendingNavKind = kind;
    void goto(localizeHref(targetPath)).finally(() => {
      if (this.pendingNavPath === targetPath) {
        this.pendingNavPath = null;
        this.pendingNavKind = null;
      }
    });
  }

  async openNewTab(
    orgId: string,
    path?: string,
    title = "Orbis",
    dedupe = false,
  ) {
    if (!orgId) return;
    const targetPath = path || `/${orgId}`;
    if (dedupe) {
      const existing = this.tabs.find((t) => t.path === targetPath);
      if (existing) {
        await this.activateTab(orgId, existing.id);
        return;
      }
    }

    if (!(await this.canSwitchAwayFromActiveTab())) return;

    const tab: OpenTab = { id: createId(), path: targetPath, title };
    this.appendTab(tab);
    this.activeTabId = tab.id;
    this.persist(orgId);
    this.navigateToTab(targetPath, "new-tab");
  }

  async activateTab(orgId: string, id: string) {
    if (id === this.activeTabId) return;
    const tab = this.tabs.find((t) => t.id === id);
    if (!tab) return;
    if (!(await this.canSwitchAwayFromActiveTab())) return;
    this.activeTabId = tab.id;
    this.persist(orgId);
    this.navigateToTab(tab.path, "switch-tab");
  }

  async closeTab(orgId: string, id: string) {
    const idx = this.tabs.findIndex((t) => t.id === id);
    if (idx === -1) return;

    const target = this.tabs[idx];
    if (!(await this.canCloseTab(orgId, target))) return;

    const currentIdx = this.tabs.findIndex((t) => t.id === id);
    if (currentIdx === -1) return;
    this.clearDraft(id);
    const removed = this.tabs[currentIdx];
    this.closedStack.push(removed);
    if (this.closedStack.length > MAX_TABS) {
      this.closedStack.shift();
    }
    this.canReopen = this.closedStack.length > 0;

    if (this.tabs.length === 1) {
      const homePath = `/${orgId}`;
      if (removed.path === homePath) return;
      this.tabs = [{ id: createId(), path: homePath, title: removed.title }];
      this.activeTabId = this.tabs[0].id;
      this.persist(orgId);
      this.navigateToTab(homePath, "close-tab");
      return;
    }

    const remaining = this.tabs.filter((t) => t.id !== id);
    this.tabs = remaining;

    if (this.activeTabId === id) {
      const fallback = remaining[Math.min(currentIdx, remaining.length - 1)];
      this.activeTabId = fallback.id;
      this.persist(orgId);
      this.navigateToTab(fallback.path, "close-tab");
    } else {
      this.persist(orgId);
    }
  }

  moveTab(orgId: string, fromId: string, toId: string) {
    if (!orgId || fromId === toId) return;
    const fromIndex = this.tabs.findIndex((t) => t.id === fromId);
    const toIndex = this.tabs.findIndex((t) => t.id === toId);
    if (fromIndex === -1 || toIndex === -1) return;

    const next = this.tabs.slice();
    const [moved] = next.splice(fromIndex, 1);
    next.splice(toIndex, 0, moved);
    this.tabs = next;
    this.persist(orgId);
  }

  async reopenLastClosed(orgId: string) {
    if (!orgId || this.closedStack.length === 0) return;
    const last = this.closedStack[this.closedStack.length - 1];
    if (!last) return;
    if (!(await this.canSwitchAwayFromActiveTab())) return;
    this.closedStack.pop();
    this.canReopen = this.closedStack.length > 0;
    const reopened: OpenTab = { ...last, id: createId(), dirty: false };
    this.appendTab(reopened);
    this.activeTabId = reopened.id;
    this.persist(orgId);
    this.navigateToTab(reopened.path, "new-tab");
  }
}

export const tabsStore = new TabsStore();
