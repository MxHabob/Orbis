/**
 * @module @orbis/mobile/api/client
 *
 * Unified API Client for Orbis Mobile.
 * Configures the @orbis/sdk client with dynamic baseUrl,
 * automatic Bearer token & platform header injection from SecureStore,
 * single-flight refresh token rotation, and in-place re-authentication recovery.
 */

import {
  createOrbisClient,
  type AuthRecoveryContext,
  type RefreshTokenResponse,
} from "@orbis/sdk";
import { Platform } from "react-native";
import {
  authStorage,
  getInstitutionSession,
  setInstitutionSession,
} from "./storage";
import { isAllowedInstitutionEndpoint } from "./institution-discovery";
import {
  finishMobileReauth,
  notifySessionInvalidated,
  notifyTokensUpdated,
  requestMobileReauth,
} from "./session-events";
import { OrbisError } from "./types";
import { onlineManager } from "@/lib/network/online-manager";

export const API_BASE_URL =
  process.env.EXPO_PUBLIC_API_URL ||
  Platform.select({
    android: "http://10.0.2.2:3000",
    ios: "http://localhost:3000",
    default: "http://localhost:3000",
  });

const NON_REFRESHABLE_CODES = new Set([
  "SESSION_IDLE_EXPIRED",
  "SESSION_ABSOLUTE_EXPIRED",
  "SESSION_REVOKED",
  "TOKEN_REUSE_DETECTED",
  "SESSION_NOT_FOUND",
  "SESSION_INVALIDATED",
  "ACCOUNT_LOCKED",
  "ACCOUNT_SUSPENDED",
  "ACCOUNT_DELETED",
]);

let generation = 0;
let currentDeploymentId: string | undefined;
let requestsSuspended = false;
let inFlightRefresh: Promise<string | null> | null = null;
let refreshController: AbortController | null = null;

export async function suspendInstitutionRequests(): Promise<void> {
  requestsSuspended = true;
  generation += 1;
  finishMobileReauth();
  refreshController?.abort();
  await inFlightRefresh;
}

export function validateInstitutionEndpoint(baseUrl: string): string {
  const parsedUrl = new URL(baseUrl);
  const isDevelopmentLoopback =
    __DEV__ &&
    parsedUrl.protocol === "http:" &&
    ["localhost", "127.0.0.1", "10.0.2.2"].includes(parsedUrl.hostname);
  if (
    !isAllowedInstitutionEndpoint(parsedUrl.toString()) &&
    !isDevelopmentLoopback
  ) {
    throw new Error("The institution endpoint is invalid.");
  }
  return parsedUrl.toString().replace(/\/+$/, "");
}

export function configureApiBaseUrl(
  baseUrl: string,
  deploymentId?: string,
): void {
  const endpoint = validateInstitutionEndpoint(baseUrl);
  if (
    !requestsSuspended &&
    endpoint === api.client.getConfig().baseUrl &&
    deploymentId === currentDeploymentId
  )
    return;
  currentDeploymentId = deploymentId;
  generation += 1;
  requestsSuspended = false;
  api = createInstitutionClient(endpoint, generation);
}

const isCurrent = (scope: number) => !requestsSuspended && scope === generation;

function requireCurrent(scope: number) {
  if (!isCurrent(scope)) {
    const error = new Error("Institution changed");
    error.name = "AbortError";
    throw error;
  }
}

function deviceHeaders(installationId: string) {
  // Keep HTTP header values ASCII, including on localized Android builds.
  const model =
    Platform.OS === "android" ? Platform.constants.Model : undefined;
  const label = model && /^[ -~]{1,80}$/.test(model) ? model : "Orbis Mobile";
  return {
    "X-Orbis-Client": "mobile",
    "X-Orbis-Device-Id": installationId,
    "X-Orbis-Device-OS": Platform.OS + " " + Platform.Version,
    "X-Orbis-Device-Name": label + " (" + Platform.OS + ")",
  };
}

export async function refreshMobileAccessToken(
  scope = generation,
): Promise<string | null> {
  if (!isCurrent(scope)) return null;
  if (inFlightRefresh) return inFlightRefresh;

  const endpoint = api.client.getConfig().baseUrl;
  const deploymentId = currentDeploymentId;
  const controller = new AbortController();
  const operation = (async () => {
    const [refreshToken, deviceId] = await Promise.all([
      authStorage.getRefreshToken(),
      authStorage.getOrCreateDeviceId(),
    ]);
    if (!refreshToken || !isCurrent(scope)) return null;
    const response = await fetch(`${endpoint}/api/v1/auth/refresh`, {
      method: "POST",
      signal: controller.signal,
      headers: {
        "Content-Type": "application/json",
        ...deviceHeaders(deviceId),
      },
      body: JSON.stringify({ refresh_token: refreshToken }),
    });
    if (!response.ok) return null;
    const envelope = (await response.json()) as {
      data?: RefreshTokenResponse;
    } & Partial<RefreshTokenResponse>;
    const payload = envelope.data ?? envelope;
    if (!payload.token || !payload.refresh_token || !isCurrent(scope))
      return null;

    await Promise.all([
      authStorage.setAccessToken(payload.token),
      authStorage.setRefreshToken(payload.refresh_token),
    ]);
    if (deploymentId) {
      const snapshot = await getInstitutionSession(deploymentId);
      if (
        snapshot &&
        (!snapshot.endpoint ||
          validateInstitutionEndpoint(snapshot.endpoint) === endpoint)
      ) {
        await setInstitutionSession(deploymentId, {
          ...snapshot,
          token: payload.token,
          refreshToken: payload.refresh_token,
          sessionMeta: payload.session
            ? JSON.stringify(payload.session)
            : snapshot.sessionMeta,
        });
      }
    }
    if (!isCurrent(scope)) return null;
    notifyTokensUpdated({
      token: payload.token,
      refreshToken: payload.refresh_token,
      session: payload.session ?? null,
    });
    return payload.token;
  })().catch(() => null);
  inFlightRefresh = operation;
  refreshController = controller;
  try {
    return await operation;
  } finally {
    if (inFlightRefresh === operation) {
      inFlightRefresh = null;
      refreshController = null;
    }
  }
}

const SAFE_OFFLINE_METHODS = new Set(["GET", "HEAD", "OPTIONS"]);

function createInstitutionClient(baseUrl: string, scope: number) {
  const client = createOrbisClient({
    baseUrl,
    fetch: async (input, init) => {
      requireCurrent(scope);
      const response = await fetch(input, init);
      requireCurrent(scope);
      return response;
    },
    headers: async () => {
      requireCurrent(scope);
      const [token, deviceId] = await Promise.all([
        authStorage.getAccessToken(),
        authStorage.getOrCreateDeviceId(),
      ]);
      requireCurrent(scope);
      const headers: Record<string, string> = {
        ...deviceHeaders(deviceId),
      };
      if (token) headers.Authorization = `Bearer ${token}`;
      return headers;
    },
    refreshAccessToken: async (context: AuthRecoveryContext) => {
      if (!isCurrent(scope)) return null;
      if (!context.code || !NON_REFRESHABLE_CODES.has(context.code)) {
        const refreshed = await refreshMobileAccessToken(scope);
        if (refreshed) return refreshed;
      }
      if (
        !isCurrent(scope) ||
        [
          "ACCOUNT_LOCKED",
          "ACCOUNT_SUSPENDED",
          "ACCOUNT_DELETED",
          "TOKEN_REUSE_DETECTED",
          "SESSION_REVOKED",
        ].includes(context.code ?? "")
      )
        return null;
      const recovered = await requestMobileReauth(context);
      return isCurrent(scope) ? recovered : null;
    },
    onUnauthorized: () => {
      if (isCurrent(scope)) notifySessionInvalidated();
    },
  });
  client.client.interceptors.request.use((request) => {
    requireCurrent(scope);
    if (
      !onlineManager.isOnline() &&
      !SAFE_OFFLINE_METHODS.has(request.method.toUpperCase())
    ) {
      throw new OrbisError(
        "This action requires a connection.",
        "OFFLINE_WRITE_BLOCKED",
      );
    }
    return request;
  });
  return client;
}

export let api = createInstitutionClient(API_BASE_URL, generation);

export async function requestPasswordRecovery(body: {
  identifier: string;
  org_id: string;
}): Promise<void> {
  await api.client.post({
    url: "/api/v1/auth/password-recovery/request",
    body,
    headers: { "Content-Type": "application/json" },
    throwOnError: true,
  });
}

export { api as default };
