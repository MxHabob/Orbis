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

export interface MobileLiveSession {
  id: string;
  title: string;
  title_ar?: string | null;
  provider: string;
  room_name: string;
  external_join_url?: string | null;
  status: string;
  scheduled_start_at?: string | null;
}

export interface MobileJoinTokenResponse {
  session_id: string;
  provider: string;
  room_name: string;
  role: string;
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
