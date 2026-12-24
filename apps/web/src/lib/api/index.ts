/**
 * @module api
 *
 * Factory for the OrbisApiClient. Automatically selects the correct transport:
 *   - LocalClient (Tauri IPC) when running inside the Tauri desktop shell
 *   - RemoteClient (HTTP fetch) when running in a browser or web preview
 *
 * Usage:
 *   import { getApiClient } from '#lib/api';
 *   const api = getApiClient();
 *   const org = await api.getCurrentOrg();
 */

export type { OrbisApiClient } from "./types";
export * from "./types";
export { queryKeys } from "./query-keys";
export { queryClient } from "./query-client";
export { api } from "./client";

export { isDesktopApp } from "./runtime";
export const listenForDeepLinks = () => {};
export const createDeepLink = () => "";

export const extractErrorMessage = (e: unknown): string => {
  if (e instanceof Error) return e.message;
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e)
    return String((e as any).message);
  return "An unknown error occurred";
};

export class OrbisError extends Error {
  details?: unknown;
  code?: string;

  constructor(message: string, details?: unknown, code?: string) {
    super(message);
    this.name = "OrbisError";
    this.details = details;
    this.code = code;
  }

  static fromUnknown(e: unknown): OrbisError {
    if (e instanceof OrbisError) return e;
    if (e instanceof Error)
      return new OrbisError(e.message, (e as any).details);
    if (typeof e === "string") return new OrbisError(e);
    if (e && typeof e === "object") {
      const msg = (e as any).message || "An unknown error occurred";
      return new OrbisError(String(msg), (e as any).details, (e as any).code);
    }
    return new OrbisError("An unknown error occurred");
  }
}

export { dedup } from "./dedup";
export {
  registerSessionRecoveryHandler,
  registerTokenUpdatedHandler,
} from "./session-recovery";
export { prefetchRouteData } from "./prefetch";
export { loadPageBundle } from "./batch";
export type { CursorRequest, CursorPage, PageBundleResult } from "./batch";

export type {
  UserDto as User,
  SessionResponse as UserSession,
  EnrollmentDto as Enrollment,
} from "./types";

import type { ConnectionConfig, OrbisApiClient } from "./types";
import { invokeDesktopCommand } from "./desktop-command-performance";
import { UnifiedClient } from "./unified-client";
import { queryClient } from "./query-client";
import { realtimeSync } from "./realtime-sync";
import { isDesktopApp } from "./runtime";

let _instance: OrbisApiClient | null = null;
let _configuredMode: "local" | "api" | null = null;
let _configuredBaseUrl: string | null = null;
let _desktopInitPromise: Promise<void> | null = null;

export function isApiClientConfigured(): boolean {
  return _configuredMode !== null;
}

/**
 * Ensures the Desktop API client matches the persisted connection config
 * before any route (such as /bootstrap or /login after a reload) defaults to IPC.
 */
export async function ensureDesktopApiClientConfigured(): Promise<void> {
  if (!isDesktopApp || _configuredMode !== null) return;
  if (!_desktopInitPromise) {
    _desktopInitPromise = (async () => {
      try {
        const config = await invokeDesktopCommand<ConnectionConfig>(
          "connection_get_config",
        );
        if (_configuredMode !== null) return;
        if (config.mode === "api" && config.api?.server_url?.trim()) {
          configureApiClient("api", config.api.server_url.trim());
        }
      } catch {
        // Ignore and allow startup/connection setup to handle fallback
      } finally {
        _desktopInitPromise = null;
      }
    })();
  }
  await _desktopInitPromise;
}

/**
 * Returns a singleton OrbisApiClient instance.
 *
 * - Inside Tauri → LocalClient (IPC)
 * - In browser   → RemoteClient (HTTP to default server URL)
 */
export function getApiClient(): OrbisApiClient {
  if (_instance) return _instance;

  if (isDesktopApp) {
    return configureApiClient("local");
  } else {
    const configured = import.meta.env?.VITE_API_URL;
    const baseUrl =
      configured === "same-origin" || configured === "/"
        ? typeof window !== "undefined"
          ? window.location.origin
          : "http://localhost:3000"
        : configured || "http://localhost:3000";
    return configureApiClient("api", baseUrl);
  }
}

export function configureApiClient(
  mode: "local" | "api",
  baseUrl?: string,
): OrbisApiClient {
  if (mode === "api" && !baseUrl?.trim()) {
    throw new Error("An API base URL is required for API connection mode");
  }

  const normalizedBaseUrl = mode === "api" ? baseUrl!.replace(/\/$/, "") : null;
  if (
    _instance &&
    _configuredMode === mode &&
    _configuredBaseUrl === normalizedBaseUrl
  ) {
    return _instance;
  }

  if (_instance) {
    queryClient.clear();
    realtimeSync.stop();
  }
  _configuredMode = mode;
  _configuredBaseUrl = normalizedBaseUrl;
  _instance =
    mode === "api"
      ? new UnifiedClient("http", normalizedBaseUrl!)
      : new UnifiedClient("ipc");
  return _instance;
}

export function getConnectionScope(): string {
  getApiClient();
  return _configuredMode === "api" ? `api:${_configuredBaseUrl}` : "local";
}

export function setRemoteSessionToken(token: string | null): void {
  const client = getApiClient();
  if (client instanceof UnifiedClient) client.setToken(token);
  if (_configuredMode === "api") {
    realtimeSync.configure(_configuredBaseUrl, token);
  } else {
    realtimeSync.stop();
  }
}

/**
 * Reset the singleton (useful for tests or logout flows).
 */
export function resetApiClient(): void {
  realtimeSync.stop();
  queryClient.clear();
  _instance = null;
  _configuredMode = null;
  _configuredBaseUrl = null;
}
