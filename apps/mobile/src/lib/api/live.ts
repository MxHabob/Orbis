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

export async function fetchLiveSessions(): Promise<MobileLiveSession[]> {
  const res = await api.client.get<{ data?: MobileLiveSession[] }>({
    url: "/api/v1/live/sessions",
  });
  if (res.error) {
    throw new Error("Failed to load live sessions");
  }
  const payload = res.data as
    | { data?: MobileLiveSession[] }
    | MobileLiveSession[]
    | undefined;
  if (Array.isArray(payload)) {
    return payload;
  }
  return payload?.data ?? [];
}

export async function requestLiveJoinToken(
  sessionId: string,
): Promise<MobileJoinTokenResponse> {
  const res = await api.client.post<{ data?: MobileJoinTokenResponse }>({
    url: `/api/v1/live/sessions/${encodeURIComponent(sessionId)}/join-token`,
  });
  if (res.error) {
    throw new Error("Failed to join live session");
  }
  const payload = res.data as
    | { data?: MobileJoinTokenResponse }
    | MobileJoinTokenResponse
    | undefined;
  if (payload && "data" in payload && payload.data) {
    return payload.data;
  }
  return payload as MobileJoinTokenResponse;
}
