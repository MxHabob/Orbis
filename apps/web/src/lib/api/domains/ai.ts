import type { ApiTransport } from "../transport";
import { ApiRequestError } from "../transport";
import {
  listTasks as sdk_listTasks,
  runTick as sdk_runTick,
  getTask as sdk_getTask,
  executeTask as sdk_executeTask,
  retryTask as sdk_retryTask,
  dismissTask as sdk_dismissTask,
  getDiagnostics as sdk_getDiagnostics,
} from "@orbis/sdk";
import type {
  AiChatRequest,
  AiChatResponse,
  AiCustomReportRequest,
  AiCustomReportResponse,
  AiToolDefinition,
  AiStoredSession,
  ListTasksResponse,
  AutopilotTaskDto,
  AutopilotDiagnosticsDto,
} from "../types";

export function createAiApi(transport: ApiTransport) {
  const api = {
    // ── AI Platform ─────────────────────────────────────────────
    async aiChat(req: AiChatRequest): Promise<AiChatResponse> {
      return transport.requestJson<AiChatResponse>(
        "POST",
        "/api/v1/ai/chat",
        req,
      );
    },

    async aiListTools(): Promise<AiToolDefinition[]> {
      return transport.requestJson<AiToolDefinition[]>(
        "GET",
        "/api/v1/ai/tools",
      );
    },

    async aiExecuteTool(
      toolName: string,
      args: Record<string, unknown>,
    ): Promise<Record<string, unknown>> {
      return transport.requestJson<Record<string, unknown>>(
        "POST",
        "/api/v1/ai/actions/execute",
        { tool_name: toolName, arguments: args },
      );
    },

    async aiCreateCustomReport(
      request: AiCustomReportRequest,
    ): Promise<AiCustomReportResponse> {
      const response = await transport.transportFetch(
        `${transport.baseUrl}/api/v1/reports/custom`,
        {
          method: "POST",
          headers: {
            "Content-Type": "application/json",
            ...(transport.token
              ? { Authorization: `Bearer ${transport.token}` }
              : {}),
          },
          body: JSON.stringify(request),
        },
      );
      if (!response.ok) {
        const body = (await response.json().catch(() => null)) as {
          message?: string;
        } | null;
        throw new ApiRequestError(response.status, body ?? response.statusText);
      }
      const result = (await response.json()) as {
        data: AiCustomReportResponse;
      };
      return result.data;
    },

    async aiSaveSession(session: AiStoredSession): Promise<boolean> {
      if (typeof window !== "undefined" && window.localStorage) {
        localStorage.setItem(
          `remote_ai_session_${session.id}`,
          JSON.stringify(session),
        );
      }
      return true;
    },

    async aiLoadSessions(orgId: string): Promise<AiStoredSession[]> {
      const sessions: AiStoredSession[] = [];
      if (typeof window !== "undefined" && window.localStorage) {
        for (let i = 0; i < localStorage.length; i++) {
          const key = localStorage.key(i);
          if (key && key.startsWith("remote_ai_session_")) {
            try {
              const s = JSON.parse(localStorage.getItem(key) || "");
              if (s && (!orgId || s.org_id === orgId)) sessions.push(s);
            } catch {}
          }
        }
      }
      return sessions.sort((a, b) => b.updated_at - a.updated_at);
    },

    async aiDeleteSession(_orgId: string, sessionId: string): Promise<boolean> {
      if (typeof window !== "undefined" && window.localStorage) {
        localStorage.removeItem(`remote_ai_session_${sessionId}`);
      }
      return true;
    },

    async aiSaveContext(
      orgId: string,
      context: Record<string, unknown>,
    ): Promise<boolean> {
      if (typeof window !== "undefined" && window.localStorage) {
        localStorage.setItem(
          `remote_ai_context_${orgId}`,
          JSON.stringify(context),
        );
      }
      return true;
    },

    async aiLoadContext(
      orgId: string,
    ): Promise<Record<string, unknown> | null> {
      if (typeof window !== "undefined" && window.localStorage) {
        const raw = localStorage.getItem(`remote_ai_context_${orgId}`);
        if (raw) {
          try {
            return JSON.parse(raw);
          } catch {}
        }
      }
      return null;
    },

    // ── Autopilot System ────────────────────────────────────────
    async autopilotListTasks(params?: {
      status?: string;
      task_type?: string;
      limit?: number;
      offset?: number;
    }): Promise<ListTasksResponse> {
      return (await transport.call(
        sdk_listTasks({ client: transport.client, query: params as any }),
      )) as any;
    },

    async autopilotRunTick(dryRun?: boolean): Promise<AutopilotTaskDto[]> {
      return (
        ((await transport.call(
          sdk_runTick({
            client: transport.client,
            body: { dry_run: dryRun ?? false } as any,
          }),
        )) as any) ?? []
      );
    },

    async autopilotGetTask(id: string): Promise<AutopilotTaskDto> {
      return (await transport.call(
        sdk_getTask({ client: transport.client, path: { id } }),
      )) as any;
    },

    async autopilotExecuteTask(id: string): Promise<AutopilotTaskDto> {
      return (await transport.call(
        sdk_executeTask({ client: transport.client, path: { id } }),
      )) as any;
    },

    async autopilotRetryTask(id: string): Promise<AutopilotTaskDto> {
      return (await transport.call(
        sdk_retryTask({ client: transport.client, path: { id } }),
      )) as any;
    },

    async autopilotDismissTask(id: string): Promise<AutopilotTaskDto> {
      return (await transport.call(
        sdk_dismissTask({ client: transport.client, path: { id } }),
      )) as any;
    },

    async autopilotGetDiagnostics(): Promise<AutopilotDiagnosticsDto> {
      return (await transport.call(
        sdk_getDiagnostics({ client: transport.client }),
      )) as any;
    },
  };
  return api;
}
