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
import { authStorage } from "./storage";
import { isAllowedInstitutionEndpoint } from "./institution-discovery";
import {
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

export function configureApiBaseUrl(baseUrl: string): void {
  const parsedUrl = new URL(baseUrl);
  const isDevelopmentLoopback =
    __DEV__ &&
    parsedUrl.protocol === "http:" &&
    ["localhost", "127.0.0.1", "10.0.2.2"].includes(parsedUrl.hostname);
  if (
    !isAllowedInstitutionEndpoint(parsedUrl.toString()) &&
    !isDevelopmentLoopback
  ) {
    throw new Error(
      "The Orbis server must use HTTPS or a private IPv4 address over HTTP.",
    );
  }
  api.client.setConfig({ baseUrl: parsedUrl.toString().replace(/\/+$/, "") });
}

let inFlightMobileRefresh: Promise<string | null> | null = null;

export async function refreshMobileAccessToken(): Promise<string | null> {
  if (inFlightMobileRefresh) {
    return inFlightMobileRefresh;
  }

  inFlightMobileRefresh = (async () => {
    const refreshToken = await authStorage.getRefreshToken();
    if (!refreshToken) return null;

    const baseUrl = api.client.getConfig().baseUrl || API_BASE_URL;
    const deviceId = await authStorage.getOrCreateDeviceId();

    try {
      const response = await fetch(`${baseUrl}/api/v1/auth/refresh`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          "X-Orbis-Client": "mobile",
          "X-Orbis-Device-Id": deviceId,
          "X-Orbis-Device-Os": Platform.OS,
          "X-Orbis-Device-Name": `Orbis Mobile (${Platform.OS})`,
        },
        body: JSON.stringify({ refresh_token: refreshToken }),
      });

      if (response.status === 409) {
        await new Promise((resolve) => setTimeout(resolve, 150));
        const [latestAccess, latestRefresh] = await Promise.all([
          authStorage.getAccessToken(),
          authStorage.getRefreshToken(),
        ]);
        if (latestAccess && latestRefresh && latestRefresh !== refreshToken) {
          return latestAccess;
        }
        return null;
      }

      if (!response.ok) {
        return null;
      }

      const envelope = (await response.json()) as {
        data?: RefreshTokenResponse;
      } & Partial<RefreshTokenResponse>;
      const payload = envelope.data ?? (envelope as RefreshTokenResponse);
      if (!payload?.token || !payload?.refresh_token) {
        return null;
      }

      await Promise.all([
        authStorage.setAccessToken(payload.token),
        authStorage.setRefreshToken(payload.refresh_token),
      ]);
      notifyTokensUpdated({
        token: payload.token,
        refreshToken: payload.refresh_token,
        session: payload.session ?? null,
      });
      return payload.token;
    } catch {
      return null;
    }
  })();

  try {
    return await inFlightMobileRefresh;
  } finally {
    inFlightMobileRefresh = null;
  }
}

async function recoverMobileSession(
  context: AuthRecoveryContext,
): Promise<string | null> {
  if (!context.code || !NON_REFRESHABLE_CODES.has(context.code)) {
    const refreshed = await refreshMobileAccessToken();
    if (refreshed) return refreshed;
  }
  return requestMobileReauth(context);
}

export const api = createOrbisClient({
  baseUrl: API_BASE_URL,
  headers: async (): Promise<Record<string, string>> => {
    const [token, deviceId] = await Promise.all([
      authStorage.getAccessToken(),
      authStorage.getOrCreateDeviceId(),
    ]);
    const h: Record<string, string> = {
      "X-Orbis-Client": "mobile",
      "X-Orbis-Device-Id": deviceId,
      "X-Orbis-Device-Os": Platform.OS,
      "X-Orbis-Device-Name": `Orbis Mobile (${Platform.OS})`,
    };
    if (token) {
      h["Authorization"] = `Bearer ${token}`;
    }
    return h;
  },
  refreshAccessToken: recoverMobileSession,
  onTokenRefreshed: async (token: string) => {
    await authStorage.setAccessToken(token);
  },
  onUnauthorized: notifySessionInvalidated,
});

const SAFE_OFFLINE_METHODS = new Set(["GET", "HEAD", "OPTIONS"]);

api.client.interceptors.request.use((request) => {
  if (
    !onlineManager.isOnline() &&
    !SAFE_OFFLINE_METHODS.has(request.method.toUpperCase())
  ) {
    throw new OrbisError(
      "This action requires an internet connection and was not saved.",
      "OFFLINE_WRITE_BLOCKED",
    );
  }

  return request;
});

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

export default api;
