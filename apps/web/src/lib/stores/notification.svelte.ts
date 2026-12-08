/**
 * @module stores/notification
 *
 * Svelte 5 Rune-based Notification Store for Orbis Desktop.
 * Manages notification state, unread badge count, real-time Tauri event listening,
 * live SSE stream subscriptions, read/dismiss mutations, and toast triggers.
 */

import { toast } from "@orbis/ui";
import { soundEngine } from "$lib/core/sound/sound-engine.svelte";
import { api, extractErrorMessage } from "$lib/api";
import { subscribeTokenUpdated } from "$lib/api/session-recovery";
import { isDesktopApp } from "$lib/api/runtime";
import type { NotificationDto } from "$lib/api/types";
import * as m from "$lib/paraglide/messages";

type NotificationListFilter = {
  category?: string;
  is_dismissed?: boolean;
};

class NotificationStore {
  items = $state<NotificationDto[]>([]);
  unreadCount = $state(0);
  isLoading = $state(false);
  isLoaded = $state(false);
  isArchiving = $state(false);
  loadError = $state(false);
  activeFilter = $state<NotificationListFilter>({ is_dismissed: false });

  hasUnread = $derived(this.unreadCount > 0);

  private unlistenFn: (() => void) | null = null;
  private unlistenToken: (() => void) | null = null;
  private unlistenNotificationAction: { unregister: () => void } | null = null;
  private sseSource: EventSource | null = null;
  private lastSseBaseUrl: string | null = null;
  private loadRequestId = 0;

  async init(): Promise<void> {
    if (this.isLoaded || this.isLoading) return;
    await Promise.all([this.loadUnreadCount(), this.loadNotifications()]);
    void this.setupLiveUpdates();
  }

  async loadNotifications(
    filter: NotificationListFilter = this.activeFilter,
  ): Promise<void> {
    const sameFilter =
      this.activeFilter.category === filter.category &&
      this.activeFilter.is_dismissed === filter.is_dismissed;
    if (this.isLoading && sameFilter) return;
    this.activeFilter = { ...filter };
    const requestId = ++this.loadRequestId;
    this.isLoading = true;
    this.loadError = false;
    try {
      const res = await api.listNotifications(this.activeFilter);
      if (requestId !== this.loadRequestId) return;
      this.items = Array.isArray(res) ? res : [];
      this.isLoaded = true;
    } catch (e: unknown) {
      if (requestId !== this.loadRequestId) return;
      console.warn("Failed to load notifications:", extractErrorMessage(e));
      this.items = [];
      this.loadError = true;
    } finally {
      if (requestId === this.loadRequestId) this.isLoading = false;
    }
  }

  async loadUnreadCount(): Promise<void> {
    try {
      const res = await api.getUnreadNotificationCount();
      this.unreadCount = res?.count ?? 0;
    } catch (e: unknown) {
      console.warn("Failed to load unread count:", extractErrorMessage(e));
    }
  }

  async markAsRead(id: string): Promise<void> {
    // Optimistic update
    const item = this.items.find((n) => n.id === id);
    if (item && !item.is_read) {
      item.is_read = true;
      item.read_at = new Date().toISOString();
      if (this.unreadCount > 0) this.unreadCount--;
    }

    try {
      await api.markNotificationRead(id);
    } catch (e: unknown) {
      console.warn("Failed to mark notification read:", extractErrorMessage(e));
      await this.loadUnreadCount();
    }
  }

  async markAllAsRead(): Promise<void> {
    // Optimistic update
    for (const item of this.items) {
      item.is_read = true;
    }
    this.unreadCount = 0;

    try {
      await api.markAllNotificationsRead();
    } catch (e: unknown) {
      console.warn("Failed to mark all read:", extractErrorMessage(e));
      await this.loadUnreadCount();
      await this.loadNotifications();
    }
  }

  async dismiss(id: string): Promise<void> {
    // Optimistic update
    const prev = this.items;
    const item = prev.find((n) => n.id === id);
    if (item && !item.is_read && this.unreadCount > 0) {
      this.unreadCount--;
    }
    this.items = this.items.filter((n) => n.id !== id);

    try {
      await api.dismissNotification(id);
    } catch (e: unknown) {
      console.warn("Failed to dismiss notification:", extractErrorMessage(e));
      this.items = prev;
    }
  }

  async archiveAll(): Promise<void> {
    if (this.isArchiving) return;
    this.isArchiving = true;

    try {
      await api.dismissAllNotifications();
      this.items = [];
      this.unreadCount = 0;
      await Promise.all([this.loadNotifications(), this.loadUnreadCount()]);
    } catch (error) {
      // Fallback for older remote servers without /dismiss-all: process in small sequential chunks
      const status = (error as { status?: number })?.status;
      if (status === 404 || status === 405) {
        await this.archiveAllChunkedFallback();
        return;
      }
      console.error("Failed to archive all notifications:", error);
      toast.error(extractErrorMessage(error));
    } finally {
      this.isArchiving = false;
    }
  }

  private async archiveAllChunkedFallback(): Promise<void> {
    const notifications: NotificationDto[] = [];
    const pageSize = 50;
    let offset = 0;

    try {
      while (true) {
        const page = await api.listNotifications({
          is_dismissed: false,
          limit: pageSize,
          offset,
        });
        notifications.push(...page);
        if (page.length < pageSize) break;
        offset += page.length;
      }

      const chunkSize = 4;
      for (let i = 0; i < notifications.length; i += chunkSize) {
        const chunk = notifications.slice(i, i + chunkSize);
        const results = await Promise.allSettled(
          chunk.map((item) => api.dismissNotification(item.id)),
        );
        const failure = results.find(
          (result): result is PromiseRejectedResult =>
            result.status === "rejected",
        );
        if (failure) {
          throw failure.reason;
        }
      }

      await Promise.all([this.loadNotifications(), this.loadUnreadCount()]);
    } catch (error) {
      console.error("Failed to archive all notifications:", error);
      toast.error(extractErrorMessage(error));
    }
  }

  private async setupEventListener(): Promise<void> {
    if (!isDesktopApp) return;

    try {
      const { listen } = await import("@tauri-apps/api/event");
      const unlisten = await listen<{ id: string; title: string }>(
        "notification-created",
        (event) => {
          this.unreadCount++;
          void this.loadNotifications();
          toast.info(event.payload.title);
          void this.notifySystem();
        },
      );
      this.unlistenFn = unlisten;
    } catch (e: unknown) {
      console.debug("Tauri event listener setup skipped:", e);
    }
  }

  private async setupLiveUpdates(): Promise<void> {
    if (typeof window === "undefined") return;
    if (isDesktopApp) {
      try {
        const { onAction } = await import("@tauri-apps/plugin-notification");
        this.unlistenNotificationAction = await onAction((event) => {
          if (event.actionId === "tap") {
            void this.openFromSystemNotification();
          }
        });
      } catch (e: unknown) {
        console.warn(
          "Failed to register system notification action listener:",
          extractErrorMessage(e),
        );
      }
    }

    try {
      let baseUrl = import.meta.env?.VITE_API_URL ?? "http://localhost:3000";
      if (isDesktopApp) {
        const connection = await api.connectionGetConfig();
        if (connection.mode !== "api") {
          await this.setupEventListener();
          return;
        }
        if (!connection.api?.server_url) {
          console.warn(
            "Cannot start notification stream: API server URL is missing.",
          );
          return;
        }
        baseUrl = connection.api.server_url;
      }

      if (!this.unlistenToken) {
        this.unlistenToken = subscribeTokenUpdated((newToken) => {
          if (this.lastSseBaseUrl && newToken) {
            this.setupSse(this.lastSseBaseUrl, newToken);
          }
        });
      }
      this.setupSse(baseUrl);
    } catch (e: unknown) {
      console.warn(
        "Failed to set up notification updates:",
        extractErrorMessage(e),
      );
    }
  }

  private setupSse(baseUrl: string, explicitToken?: string): void {
    if (typeof EventSource === "undefined") return;

    try {
      const endpoint = baseUrl.replace(/\/+$/, "");
      this.lastSseBaseUrl = endpoint;
      const scope =
        localStorage.getItem("orbis_connection_scope") ||
        sessionStorage.getItem("orbis_connection_scope");
      if (scope !== `api:${endpoint}`) return;
      const token =
        explicitToken ||
        localStorage.getItem("orbis_token") ||
        sessionStorage.getItem("orbis_token");
      if (!token) return;

      if (this.sseSource) {
        this.sseSource.close();
        this.sseSource = null;
      }

      const url = `${endpoint}/api/v1/notifications/stream?token=${encodeURIComponent(token)}`;
      const es = new EventSource(url);
      es.addEventListener("notification", (e) => {
        try {
          const notif = JSON.parse(e.data) as NotificationDto;
          this.unreadCount++;
          if (
            !this.activeFilter.is_dismissed &&
            (!this.activeFilter.category ||
              notif.category === this.activeFilter.category)
          ) {
            this.items = [
              notif,
              ...this.items.filter((i) => i.id !== notif.id),
            ];
          }
          toast.info(notif.title, { sound: false });
          soundEngine.play("notification", {
            category: "notifications",
            dedupeKey: `notification:${notif.id}`,
          });
          void this.notifySystem(notif);
        } catch (err: unknown) {
          console.debug("Error parsing SSE notification payload:", err);
        }
      });
      this.sseSource = es;
    } catch (e: unknown) {
      console.debug("SSE setup skipped:", e);
    }
  }

  private async openFromSystemNotification(): Promise<void> {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const appWindow = getCurrentWindow();
      await appWindow.show();
      await appWindow.setFocus();
    } catch (e: unknown) {
      console.warn(
        "Failed to open Orbis from system notification:",
        extractErrorMessage(e),
      );
    }
  }

  private async notifySystem(notif?: NotificationDto): Promise<void> {
    if (
      !isDesktopApp ||
      document.visibilityState !== "hidden" ||
      localStorage.getItem("orbis_system_notifications_enabled") !== "true"
    ) {
      return;
    }

    soundEngine.play("notification", {
      category: "notifications",
      dedupeKey: notif ? `notification:${notif.id}` : undefined,
    });

    try {
      const { isPermissionGranted, sendNotification } = await import(
        "@tauri-apps/plugin-notification"
      );
      if (!(await isPermissionGranted())) return;

      await sendNotification({
        title: notif?.title || "Orbis",
        body: notif?.body || m.notification_system_body(),
      });
    } catch (e: unknown) {
      console.warn(
        "Failed to show system notification:",
        extractErrorMessage(e),
      );
    }
  }

  destroy(): void {
    if (this.unlistenFn) {
      this.unlistenFn();
      this.unlistenFn = null;
    }
    if (this.unlistenToken) {
      this.unlistenToken();
      this.unlistenToken = null;
    }
    if (this.unlistenNotificationAction) {
      this.unlistenNotificationAction.unregister();
      this.unlistenNotificationAction = null;
    }
    if (this.sseSource) {
      this.sseSource.close();
      this.sseSource = null;
    }
  }
}

export const notificationStore = new NotificationStore();
