/**
 * @module @orbis/mobile/lib/api/notifications
 *
 * API functions for the notification system.
 * Wraps the base HTTP client until the SDK generator includes notification endpoints.
 */

import { api } from "./client";
import type {
  ApiResponse,
  ListNotificationsParams,
  MarkAllReadDto,
  NotificationDto,
  NotificationPreferenceInput,
  NotificationPreferenceResponseDto,
  UnreadCountDto,
} from "./types";

function extractData<T>(response: unknown): T {
  if (
    typeof response === "object" &&
    response !== null &&
    "error" in response &&
    response.error !== undefined &&
    response.error !== null
  ) {
    const err = response.error;
    const message =
      err instanceof Error
        ? err.message
        : typeof err === "object" &&
            "message" in err &&
            typeof err.message === "string"
          ? err.message
          : typeof err === "string"
            ? err
            : "Notification request failed.";
    throw new Error(message);
  }

  let data = response;
  while (typeof data === "object" && data !== null && "data" in data) {
    data = (data as Record<string, unknown>).data;
  }
  if (data === undefined || data === null) {
    throw new Error("Notification response did not include data.");
  }
  return data as T;
}

export async function fetchNotifications(
  params?: ListNotificationsParams,
): Promise<NotificationDto[]> {
  const res = await api.listNotifications({
    query: params,
  });
  return extractData<NotificationDto[]>(res);
}

export async function fetchUnreadCount(): Promise<number> {
  const res = await api.getUnreadCount();
  const payload = extractData<UnreadCountDto>(res);
  if (typeof payload.count !== "number") {
    throw new Error("Invalid unread notification count response.");
  }
  return payload.count;
}

export async function markNotificationRead(id: string): Promise<void> {
  await api.markRead({ path: { id }, throwOnError: true });
}

export async function markAllNotificationsRead(): Promise<number> {
  const res = await api.markAllRead();
  return extractData<MarkAllReadDto>(res).updated;
}

export async function dismissNotification(id: string): Promise<void> {
  await api.dismissNotification({ path: { id }, throwOnError: true });
}

export async function dismissAllNotifications(): Promise<number> {
  const res = await api.dismissAllNotifications();
  return extractData<MarkAllReadDto>(res).updated;
}

export async function bulkApproveOverrides(input?: {
  override_type?: string;
  notes?: string;
}): Promise<{ approved_count: number; failed_count: number }> {
  const res = await api.client.post<
    ApiResponse<{ approved_count: number; failed_count: number }>
  >({
    url: "/api/v1/overrides/bulk-approve",
    body: input ?? {},
  });
  return extractData<{ approved_count: number; failed_count: number }>(res);
}

export async function fetchNotificationPreferences(): Promise<
  NotificationPreferenceResponseDto[]
> {
  const res = await api.getPreferences();
  return extractData<NotificationPreferenceResponseDto[]>(res);
}

export async function updateNotificationPreferences(
  preferences: NotificationPreferenceInput[],
): Promise<NotificationPreferenceResponseDto[]> {
  const res = await api.updatePreferences({
    body: { preferences },
  });
  return extractData<NotificationPreferenceResponseDto[]>(res);
}
