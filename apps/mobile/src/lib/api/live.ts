import {
  cancelLiveSession as sdkCancelLiveSession,
  createLiveSession as sdkCreateLiveSession,
  deleteLiveSession as sdkDeleteLiveSession,
  endLiveSession as sdkEndLiveSession,
  listLiveSessions as sdkListLiveSessions,
  requestLiveJoinToken as sdkRequestLiveJoinToken,
  startLiveSession as sdkStartLiveSession,
  updateLiveSession as sdkUpdateLiveSession,
} from "@orbis/sdk";
import { api } from "@/lib/api/client";

export type MobileLiveProvider =
  | "livekit"
  | "external_zoom"
  | "external_meet"
  | "external_jitsi"
  | "external_url";

export type MobileStudentMediaMode =
  | "listen_only"
  | "audio_only"
  | "audio_video";

export interface MobileLiveSession {
  id: string;
  section_subject_id?: string | null;
  scheduled_lesson_id?: string | null;
  lms_lesson_id?: string | null;
  title: string;
  title_ar?: string | null;
  provider: string;
  room_name: string;
  external_join_url?: string | null;
  status: string;
  scheduled_start_at?: string | null;
  settings_json?: string | null;
}

export interface MobileJoinTokenResponse {
  session_id: string;
  title?: string | null;
  title_ar?: string | null;
  participant_name?: string | null;
  host_name?: string | null;
  section_name?: string | null;
  section_name_ar?: string | null;
  provider: string;
  room_name: string;
  role: string;
  is_hidden?: boolean;
  student_media_mode?: string;
  can_publish_audio?: boolean;
  can_publish_video?: boolean;
  can_publish_screen?: boolean;
  server_url?: string | null;
  token?: string | null;
  external_join_url?: string | null;
}

function unwrapData<T>(payload: unknown): T[] {
  if (Array.isArray(payload)) return payload as T[];
  if (payload && typeof payload === "object" && "data" in payload) {
    const inner = (payload as { data?: unknown }).data;
    if (Array.isArray(inner)) return inner as T[];
  }
  return [];
}

function unwrapObject<T>(payload: unknown): T {
  if (payload && typeof payload === "object" && "data" in payload) {
    return (payload as { data: T }).data;
  }
  return payload as T;
}

export async function fetchLiveSessions(): Promise<MobileLiveSession[]> {
  const res = await sdkListLiveSessions({ client: api.client });
  if (res.error) {
    throw new Error("Failed to load live sessions");
  }
  return unwrapData<MobileLiveSession>(res.data);
}

export async function createLiveSession(body: {
  title: string;
  title_ar?: string;
  provider?: string;
  external_join_url?: string | null;
  section_subject_id?: string | null;
  scheduled_lesson_id?: string | null;
  lms_lesson_id?: string | null;
  scheduled_start_at?: string | null;
  settings_json?: string | null;
}): Promise<MobileLiveSession> {
  const res = await sdkCreateLiveSession({
    client: api.client,
    body: {
      ...body,
      provider: body.provider ?? "livekit",
    } as never,
  });
  if (res.error) {
    throw new Error("Failed to create live session");
  }
  return unwrapObject<MobileLiveSession>(res.data);
}

export async function updateLiveSession(
  sessionId: string,
  body: {
    title: string;
    title_ar?: string;
    provider?: string;
    external_join_url?: string | null;
    section_subject_id?: string | null;
    scheduled_lesson_id?: string | null;
    lms_lesson_id?: string | null;
    scheduled_start_at?: string | null;
    settings_json?: string | null;
  },
): Promise<MobileLiveSession> {
  const res = await sdkUpdateLiveSession({
    client: api.client,
    path: { id: sessionId },
    body: body as never,
  });
  if (res.error) {
    throw new Error("Failed to update live session");
  }
  return unwrapObject<MobileLiveSession>(res.data);
}

export async function requestLiveJoinToken(
  sessionId: string,
): Promise<MobileJoinTokenResponse> {
  const res = await sdkRequestLiveJoinToken({
    client: api.client,
    path: { id: sessionId },
  });
  if (res.error) {
    throw new Error("Failed to request join token");
  }
  return unwrapObject<MobileJoinTokenResponse>(res.data);
}

export async function startLiveSession(
  sessionId: string,
): Promise<MobileLiveSession> {
  const res = await sdkStartLiveSession({
    client: api.client,
    path: { id: sessionId },
  });
  if (res.error) {
    throw new Error("Failed to start live session");
  }
  return unwrapObject<MobileLiveSession>(res.data);
}

export async function endLiveSession(
  sessionId: string,
): Promise<MobileLiveSession> {
  const res = await sdkEndLiveSession({
    client: api.client,
    path: { id: sessionId },
  });
  if (res.error) {
    throw new Error("Failed to end live session");
  }
  return unwrapObject<MobileLiveSession>(res.data);
}

export async function cancelLiveSession(
  sessionId: string,
): Promise<MobileLiveSession> {
  const res = await sdkCancelLiveSession({
    client: api.client,
    path: { id: sessionId },
  });
  if (res.error) {
    throw new Error("Failed to cancel live session");
  }
  return unwrapObject<MobileLiveSession>(res.data);
}

export async function deleteLiveSession(sessionId: string): Promise<void> {
  const res = await sdkDeleteLiveSession({
    client: api.client,
    path: { id: sessionId },
  });
  if (res.error) {
    throw new Error("Failed to delete live session");
  }
}

export async function moderateLiveParticipant(
  sessionId: string,
  body: {
    identity: string;
    remove?: boolean;
    can_publish_audio?: boolean;
    can_publish_video?: boolean;
    can_publish_data?: boolean;
  },
): Promise<void> {
  const res = await api.client.post({
    url: `/api/v1/live/sessions/${sessionId}/moderation/participant`,
    body,
  });
  if (res.error) {
    throw new Error("Failed to moderate participant");
  }
}

export async function muteAllLiveParticipants(
  sessionId: string,
): Promise<{ muted_count: number }> {
  const res = await api.client.post({
    url: `/api/v1/live/sessions/${sessionId}/moderation/mute-all`,
  });
  if (res.error) {
    throw new Error("Failed to mute participants");
  }
  return unwrapObject<{ muted_count: number }>(res.data);
}

export async function updateLiveRoomModeration(
  sessionId: string,
  body: { chat_locked: boolean; slow_mode_seconds?: number },
): Promise<{ chat_locked: boolean; slow_mode_seconds: number }> {
  const res = await api.client.post({
    url: `/api/v1/live/sessions/${sessionId}/moderation/room`,
    body,
  });
  if (res.error) {
    throw new Error("Failed to update room moderation");
  }
  return unwrapObject<{ chat_locked: boolean; slow_mode_seconds: number }>(
    res.data,
  );
}
