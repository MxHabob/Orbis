import type { ApiTransport } from "../transport";

export type LiveProvider =
  | "livekit"
  | "external_zoom"
  | "external_meet"
  | "external_jitsi"
  | "external_url";

export type LiveSessionStatus = "scheduled" | "live" | "ended" | "cancelled";

export interface LiveModuleStatusDto {
  module: string;
  status: string;
  livekit_configured: boolean;
  livekit_url: string | null;
}

export type StudentMediaMode = "listen_only" | "audio_only" | "audio_video";

export interface LiveSessionSettings {
  student_media_mode?: StudentMediaMode;
}

export interface LiveSessionDto {
  id: string;
  org_id: string;
  section_subject_id: string | null;
  scheduled_lesson_id: string | null;
  lms_lesson_id: string | null;
  host_user_id: string;
  title: string;
  title_ar: string | null;
  provider: LiveProvider | string;
  room_name: string;
  external_join_url: string | null;
  status: LiveSessionStatus | string;
  scheduled_start_at: string | null;
  started_at: string | null;
  ended_at: string | null;
  recording_storage_key: string | null;
  settings_json: string | null;
  created_at: string;
}

export interface CreateLiveSessionRequest {
  title: string;
  title_ar?: string | null;
  provider?: LiveProvider;
  external_join_url?: string | null;
  section_subject_id?: string | null;
  scheduled_lesson_id?: string | null;
  lms_lesson_id?: string | null;
  scheduled_start_at?: string | null;
  settings_json?: string | null;
}

export interface UpdateLiveSessionRequest {
  title: string;
  title_ar?: string | null;
  provider?: LiveProvider;
  external_join_url?: string | null;
  section_subject_id?: string | null;
  scheduled_lesson_id?: string | null;
  lms_lesson_id?: string | null;
  scheduled_start_at?: string | null;
  settings_json?: string | null;
}

export type LiveJoinMode = "auto" | "observer_hidden" | "observer_visible";

export interface JoinTokenResponseDto {
  session_id: string;
  provider: string;
  room_name: string;
  role: "host" | "observer" | "student" | string;
  is_hidden?: boolean;
  student_media_mode: StudentMediaMode | string;
  can_publish_audio: boolean;
  can_publish_video: boolean;
  can_publish_screen: boolean;
  server_url: string | null;
  token: string | null;
  external_join_url: string | null;
}

export function createLiveApi(transport: ApiTransport) {
  return {
    async getLiveStatus(): Promise<LiveModuleStatusDto> {
      return transport.fetchApi<LiveModuleStatusDto>("/api/v1/live/status");
    },

    async listLiveSessions(params?: {
      sectionSubjectId?: string;
      status?: string;
    }): Promise<LiveSessionDto[]> {
      const sp = new URLSearchParams();
      if (params?.sectionSubjectId) {
        sp.set("section_subject_id", params.sectionSubjectId);
      }
      if (params?.status) {
        sp.set("status", params.status);
      }
      const q = sp.toString();
      return transport.fetchApi<LiveSessionDto[]>(
        `/api/v1/live/sessions${q ? `?${q}` : ""}`,
      );
    },

    async createLiveSession(
      req: CreateLiveSessionRequest,
    ): Promise<LiveSessionDto> {
      return transport.fetchApi<LiveSessionDto>("/api/v1/live/sessions", {
        method: "POST",
        body: JSON.stringify(req),
      });
    },

    async startLiveSession(sessionId: string): Promise<LiveSessionDto> {
      return transport.fetchApi<LiveSessionDto>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}/start`,
        { method: "POST" },
      );
    },

    async endLiveSession(sessionId: string): Promise<LiveSessionDto> {
      return transport.fetchApi<LiveSessionDto>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}/end`,
        { method: "POST" },
      );
    },

    async cancelLiveSession(sessionId: string): Promise<LiveSessionDto> {
      return transport.fetchApi<LiveSessionDto>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}/cancel`,
        { method: "POST" },
      );
    },

    async updateLiveSession(
      sessionId: string,
      req: UpdateLiveSessionRequest,
    ): Promise<LiveSessionDto> {
      return transport.fetchApi<LiveSessionDto>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}`,
        {
          method: "PATCH",
          body: JSON.stringify(req),
        },
      );
    },

    async deleteLiveSession(sessionId: string): Promise<void> {
      await transport.fetchApi<void>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}`,
        { method: "DELETE" },
      );
    },

    async getLiveJoinToken(
      sessionId: string,
      mode?: LiveJoinMode,
    ): Promise<JoinTokenResponseDto> {
      const q =
        mode && mode !== "auto" ? `?mode=${encodeURIComponent(mode)}` : "";
      return transport.fetchApi<JoinTokenResponseDto>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}/join-token${q}`,
        { method: "POST" },
      );
    },

    async moderateLiveParticipant(
      sessionId: string,
      body: {
        identity: string;
        remove?: boolean;
        can_publish_audio?: boolean;
        can_publish_video?: boolean;
        can_publish_data?: boolean;
      },
    ): Promise<void> {
      await transport.fetchApi<void>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}/moderation/participant`,
        { method: "POST", body: JSON.stringify(body) },
      );
    },

    async muteAllLiveParticipants(
      sessionId: string,
    ): Promise<{ muted_count: number }> {
      return transport.fetchApi<{ muted_count: number }>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}/moderation/mute-all`,
        { method: "POST" },
      );
    },

    async updateLiveRoomModeration(
      sessionId: string,
      body: { chat_locked: boolean; slow_mode_seconds?: number },
    ): Promise<{ chat_locked: boolean; slow_mode_seconds: number }> {
      return transport.fetchApi<{
        chat_locked: boolean;
        slow_mode_seconds: number;
      }>(
        `/api/v1/live/sessions/${encodeURIComponent(sessionId)}/moderation/room`,
        { method: "POST", body: JSON.stringify(body) },
      );
    },
  };
}
