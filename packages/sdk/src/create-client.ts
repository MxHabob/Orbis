/**
 * Orbis Unified API Client SDK (Enterprise Edition).
 * High-performance, type-safe communication layer with integrated
 * authentication, header injection, single-flight token refresh, and retry handling.
 */

import { client } from "./gen/client.gen.js";
import { createClient, createConfig } from "./gen/client/index.js";
import * as sdk from "./gen/sdk.gen.js";

export { client as heyApiClient } from "./gen/client.gen.js";

export interface AuthRecoveryContext {
  status: number;
  url: string;
  code?: string;
  message?: string;
  errorBody?: unknown;
}

/**
 * SDK Configuration Interfaces
 */
export interface OrbisClientOptions {
  baseUrl: string;
  fetch?: typeof fetch;
  headers?: () => Promise<Record<string, string>> | Record<string, string>;
  /**
   * Called on 401 responses (outside login/refresh endpoints) to silently obtain a new
   * access token via refresh token rotation or in-place re-authentication.
   * Return the new bearer token to transparently replay the failed request, or `null` to fail.
   */
  refreshAccessToken?: (
    context: AuthRecoveryContext,
  ) => Promise<string | null>;
  onUnauthorized?: (context?: AuthRecoveryContext) => void;
  onTokenRefreshed?: (token: string) => void | Promise<void>;
}

export type ClientOptions = OrbisClientOptions;

const DEFAULT_API_URL = "http://localhost:8017";

const resolveInitialBaseUrl = (): string => {
  if (typeof process !== "undefined" && process.env?.EXPO_PUBLIC_API_URL) {
    return process.env.EXPO_PUBLIC_API_URL;
  }
  if (typeof process !== "undefined" && process.env?.NEXT_PUBLIC_API_URL) {
    return process.env.NEXT_PUBLIC_API_URL;
  }
  return DEFAULT_API_URL;
};

// Initial default configuration
client.setConfig({
  baseUrl: resolveInitialBaseUrl(),
});

const AUTH_NO_RETRY_PATHS = [
  "/api/v1/auth/login",
  "/api/v1/auth/refresh",
  "/api/v1/auth/logout",
  "/api/v1/auth/mfa/challenge",
];

function isAuthBootstrapUrl(url: string): boolean {
  if (AUTH_NO_RETRY_PATHS.some((path) => url.includes(path))) {
    return true;
  }
  return /\/api\/v1\/auth\/identities\/(?:providers|[^/]+\/(?:authorize|login|callback))(?:[?#]|$)/.test(
    url,
  );
}

async function parseErrorBody(
  response: Response,
): Promise<{ code?: string; message?: string; raw?: unknown }> {
  try {
    const cloned = response.clone();
    const text = await cloned.text();
    if (!text) return {};
    const parsed = JSON.parse(text) as Record<string, unknown>;
    return {
      code: typeof parsed?.code === "string" ? parsed.code : undefined,
      message: typeof parsed?.message === "string" ? parsed.message : undefined,
      raw: parsed,
    };
  } catch {
    return {};
  }
}

interface RequestSnapshot {
  url: string;
  method: string;
  headers: Headers;
  body?: ArrayBuffer;
  credentials?: RequestCredentials;
  redirect?: RequestRedirect;
  signal?: AbortSignal;
}

async function captureRequestSnapshot(
  request: Request,
): Promise<RequestSnapshot | null> {
  try {
    let body: ArrayBuffer | undefined;
    if (
      request.method !== "GET" &&
      request.method !== "HEAD" &&
      request.body !== null
    ) {
      body = await request.clone().arrayBuffer();
    }
    return {
      url: request.url,
      method: request.method,
      headers: new Headers(request.headers),
      body,
      credentials: request.credentials,
      redirect: request.redirect,
      signal: request.signal,
    };
  } catch {
    return null;
  }
}

function buildRetryRequest(
  snapshot: RequestSnapshot,
  newToken: string,
): Request {
  const headers = new Headers(snapshot.headers);
  headers.set("Authorization", `Bearer ${newToken}`);
  return new Request(snapshot.url, {
    method: snapshot.method,
    headers,
    body: snapshot.body,
    credentials: snapshot.credentials ?? "omit",
    redirect: snapshot.redirect ?? "follow",
    signal: snapshot.signal,
  });
}

/**
 * MAIN CLIENT FACTORY
 * Creates an independent client with interceptors for dynamic headers,
 * URL resolution, single-flight 401 refresh & replay, and authentication recovery.
 */
export const createOrbisClient = (options: OrbisClientOptions) => {
  const { baseUrl, fetch: customFetch } = options;

  let inFlightRefresh: Promise<string | null> | null = null;

  const runSingleFlightRefresh = async (
    context: AuthRecoveryContext,
  ): Promise<string | null> => {
    if (!options.refreshAccessToken) return null;
    if (!inFlightRefresh) {
      inFlightRefresh = (async () => {
        try {
          const nextToken = await options.refreshAccessToken!(context);
          if (nextToken) {
            await options.onTokenRefreshed?.(nextToken);
          }
          return nextToken;
        } finally {
          inFlightRefresh = null;
        }
      })();
    }
    return inFlightRefresh;
  };

  const client = createClient(
    createConfig({
      baseUrl,
    }),
  );

  // Wrap fetch so 401 retries preserve POST/PUT/PATCH bodies and coordinate single-flight refresh.
  const wrappedFetchImpl = async (
    input: RequestInfo | URL,
    init?: RequestInit,
  ): Promise<Response> => {
    const activeBaseFetch = customFetch ?? globalThis.fetch;
    const req = input instanceof Request ? input : new Request(input, init);
    const skipRecovery = isAuthBootstrapUrl(req.url);
    const snapshot =
      !skipRecovery && options.refreshAccessToken
        ? await captureRequestSnapshot(req)
        : null;

    const response = await activeBaseFetch(req);
    if (response.status !== 401 || skipRecovery) {
      return response;
    }

    const parsed = await parseErrorBody(response);
    const context: AuthRecoveryContext = {
      status: response.status,
      url: req.url,
      code: parsed.code,
      message: parsed.message,
      errorBody: parsed.raw,
    };

    if (options.refreshAccessToken && snapshot) {
      try {
        const refreshedToken = await runSingleFlightRefresh(context);
        if (refreshedToken) {
          const retriedRequest = buildRetryRequest(snapshot, refreshedToken);
          const retriedResponse = await activeBaseFetch(retriedRequest);
          if (retriedResponse.status === 401) {
            const retryParsed = await parseErrorBody(retriedResponse);
            options.onUnauthorized?.({
              status: retriedResponse.status,
              url: req.url,
              code: retryParsed.code,
              message: retryParsed.message,
              errorBody: retryParsed.raw,
            });
          }
          return retriedResponse;
        }
      } catch {
        // Fall through to onUnauthorized
      }
    }

    options.onUnauthorized?.(context);
    return response;
  };

  const baseFetchRef = (customFetch ?? globalThis.fetch) as typeof fetch & {
    preconnect?: (url: string | URL, options?: unknown) => void;
  };
  const wrappedFetch = Object.assign(wrappedFetchImpl, {
    ...(typeof baseFetchRef.preconnect === "function"
      ? { preconnect: baseFetchRef.preconnect.bind(baseFetchRef) }
      : {}),
  }) as unknown as typeof fetch;

  client.setConfig({ fetch: wrappedFetch });

  client.interceptors.request.use(async (request, reqOptions) => {
    const headers = new Headers(request.headers);

    // Inject custom dynamic headers (e.g. Bearer token & client platform headers)
    if (options?.headers) {
      const extraHeaders =
        typeof options.headers === "function"
          ? await options.headers()
          : options.headers;
      Object.entries(extraHeaders).forEach(([k, v]) => {
        if (v && !headers.has(k)) {
          headers.set(k, v);
        }
      });
    }

    if (reqOptions.baseUrl !== client.getConfig().baseUrl) {
      throw new Error(
        "The Orbis API endpoint changed before this request was sent",
      );
    }

    // Body handling for React Native fetch polyfill
    const requestBody = reqOptions.serializedBody ?? request.body;

    return new Request(request.url, {
      method: request.method,
      headers: headers,
      body: requestBody,
      credentials: "omit",
      signal: request.signal,
      redirect: request.redirect,
      // @ts-expect-error - Required for streaming requests in fetch environments
      duplex: "half",
    });
  });

  // The generated module exports endpoints only. Bind each export while
  // preserving its generated request and response types for callers.
  const endpoints = Object.fromEntries(
    Object.entries(sdk).map(([name, endpoint]) => [
      name,
      (requestOptions: { client?: typeof client } = {}) =>
        (endpoint as (options: unknown) => unknown)({
          ...requestOptions,
          client: requestOptions.client ?? client,
        }),
    ]),
  ) as unknown as typeof sdk;
  return { ...endpoints, client };
};

export type OrbisClient = ReturnType<typeof createOrbisClient>;
