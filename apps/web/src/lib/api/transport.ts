/**
 * @module api/transport
 *
 * Shared HTTP & Tauri IPC transport layer for Orbis API domain modules.
 */

import {
  createOrbisClient,
  type OrbisClient,
  type OrbisErrorBody,
} from "@orbis/sdk";
import type { OrbisError } from "./index";
import { invokeDesktopCommand } from "./desktop-command-performance";
import { realtimeSync } from "./realtime-sync";
import { isDesktopApp } from "./runtime";
import { invokeSessionRecovery, notifyTokenUpdated } from "./session-recovery";

function formatApiErrorMessage(status: number, error: unknown): string {
  if (typeof error === "string" && error.trim()) {
    return error.trim();
  }
  if (typeof error === "object" && error !== null) {
    const obj = error as Record<string, unknown>;
    if (typeof obj.message === "string" && obj.message.trim()) {
      return obj.message.trim();
    }
    if (
      typeof obj.error === "object" &&
      obj.error !== null &&
      "message" in obj.error &&
      typeof (obj.error as Record<string, unknown>).message === "string"
    ) {
      const nested = String(
        (obj.error as Record<string, unknown>).message,
      ).trim();
      if (nested) return nested;
    }
    if (typeof obj.detail === "string" && obj.detail.trim()) {
      return obj.detail.trim();
    }
  }
  return `API request failed (HTTP ${status})`;
}

export class ApiRequestError extends Error {
  constructor(
    public readonly status: number,
    public readonly error: OrbisError | OrbisErrorBody | unknown,
  ) {
    super(formatApiErrorMessage(status, error));
    this.name = "ApiRequestError";
  }
}

export function unwrapHttpResponse<T>(body: unknown): T {
  if (body !== null && typeof body === "object" && "data" in body) {
    return body.data as T;
  }
  return body as T;
}

const textDecoder = new TextDecoder();

/**
 * Normalizes a binary IPC frame returned by Tauri into an `ArrayBuffer`.
 *
 * When Tauri's custom `ipc:`/`http://ipc.localhost` protocol succeeds,
 * `tauri::ipc::Response` arrives as an `ArrayBuffer`. If Tauri falls back to
 * `window.ipc.postMessage`, the raw `Vec<u8>` arrives as `number[]`
 * or an `ArrayBufferView` (`Uint8Array`).
 */
export function normalizeIpcBinaryFrame(raw: unknown): ArrayBuffer {
  if (raw instanceof ArrayBuffer) {
    return raw;
  }
  if (ArrayBuffer.isView(raw)) {
    if (
      raw.buffer instanceof ArrayBuffer &&
      raw.byteOffset === 0 &&
      raw.byteLength === raw.buffer.byteLength
    ) {
      return raw.buffer;
    }
    return new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength).slice()
      .buffer;
  }
  if (Array.isArray(raw)) {
    return Uint8Array.from(raw).buffer;
  }
  throw new TypeError(
    `Expected ArrayBuffer, ArrayBufferView, or byte array from ipc_api_request, got ${raw === null ? "null" : typeof raw}`,
  );
}

export const tauriIpcFetch = (async (
  input: RequestInfo | URL,
  init?: RequestInit,
): Promise<Response> => {
  const req = input instanceof Request ? input : new Request(input, init);
  const url = new URL(req.url);
  const path = `${url.pathname}${url.search}`;
  const headers: Record<string, string> = {};
  req.headers.forEach((value, key) => {
    headers[key] = value;
  });
  let body: number[] | null = null;
  if (req.method !== "GET" && req.method !== "HEAD") {
    const buffer = await req.arrayBuffer();
    if (buffer.byteLength > 0) {
      body = Array.from(new Uint8Array(buffer));
    }
  }
  const rawFrame = await invokeDesktopCommand<unknown>("ipc_api_request", {
    method: req.method,
    path,
    headers,
    body,
  });
  const frame = normalizeIpcBinaryFrame(rawFrame);
  if (frame.byteLength < 4) {
    throw new Error(
      `Invalid IPC response frame: expected at least 4 header bytes, got ${frame.byteLength}`,
    );
  }
  const view = new DataView(frame);
  const metaLen = view.getUint32(0, false);
  if (4 + metaLen > frame.byteLength) {
    throw new Error(
      `Invalid IPC response frame: metadata length ${metaLen} exceeds frame size ${frame.byteLength}`,
    );
  }
  const metaJson = textDecoder.decode(new Uint8Array(frame, 4, metaLen));
  const meta = JSON.parse(metaJson) as {
    status: number;
    headers: Record<string, string>;
  };
  const bodyBytes = frame.slice(4 + metaLen);
  return new Response(meta.status === 204 ? null : bodyBytes, {
    status: meta.status,
    headers: meta.headers,
  });
}) as typeof fetch;

function getOrCreateClientDeviceId(): string | null {
  if (typeof localStorage === "undefined") return null;
  try {
    const key = "orbis_device_id";
    let id = localStorage.getItem(key);
    if (!id) {
      id =
        typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
          ? crypto.randomUUID()
          : `dev-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
      localStorage.setItem(key, id);
    }
    return id;
  } catch {
    return null;
  }
}

function detectDeviceSummary(): {
  platform: "desktop" | "web";
  os?: string;
  browser?: string;
  name?: string;
} {
  const platform = isDesktopApp ? "desktop" : "web";
  if (typeof navigator === "undefined") return { platform };
  const ua = navigator.userAgent || "";
  let os = "Unknown OS";
  if (ua.includes("Windows")) os = "Windows";
  else if (ua.includes("Mac OS")) os = "macOS";
  else if (ua.includes("Linux")) os = "Linux";
  else if (ua.includes("Android")) os = "Android";
  else if (ua.includes("iPhone") || ua.includes("iPad")) os = "iOS";

  let browser = isDesktopApp ? "Orbis Desktop" : "Browser";
  if (!isDesktopApp) {
    if (ua.includes("Edg/")) browser = "Edge";
    else if (ua.includes("Chrome/")) browser = "Chrome";
    else if (ua.includes("Firefox/")) browser = "Firefox";
    else if (ua.includes("Safari/")) browser = "Safari";
  }
  return {
    platform,
    os,
    browser,
    name: `${browser} on ${os}`,
  };
}

export class ApiTransport {
  readonly mode: "ipc" | "http";
  baseUrl: string;
  token: string | null = null;
  private orbisClient: OrbisClient;

  constructor(
    modeOrBaseUrl: "ipc" | "http" | string = "http",
    baseUrl?: string,
  ) {
    if (modeOrBaseUrl === "ipc" || modeOrBaseUrl === "http") {
      this.mode = modeOrBaseUrl;
      this.baseUrl = (baseUrl ?? "http://orbis.local").replace(/\/$/, "");
    } else {
      this.mode = "http";
      this.baseUrl = modeOrBaseUrl.replace(/\/$/, "");
    }
    this.orbisClient = createOrbisClient({
      baseUrl: this.baseUrl,
      fetch: this.mode === "ipc" ? tauriIpcFetch : undefined,
      headers: (): Record<string, string> => this.buildRequestHeaders(),
      refreshAccessToken: (context) => invokeSessionRecovery(context),
      onTokenRefreshed: (token) => {
        this.setToken(token);
        notifyTokenUpdated(token);
      },
    });
  }

  get client() {
    return this.orbisClient.client;
  }

  get transportFetch(): typeof fetch {
    return this.mode === "ipc" ? tauriIpcFetch : globalThis.fetch;
  }

  buildRequestHeaders(): Record<string, string> {
    const h: Record<string, string> = {};
    if (this.token) {
      h["Authorization"] = `Bearer ${this.token}`;
    }
    const summary = detectDeviceSummary();
    h["X-Orbis-Client"] = summary.platform;
    const deviceId = getOrCreateClientDeviceId();
    if (deviceId) h["X-Orbis-Device-Id"] = deviceId;
    if (summary.name) h["X-Orbis-Device-Name"] = summary.name;
    if (summary.os) h["X-Orbis-Device-Os"] = summary.os;
    if (summary.browser) h["X-Orbis-Device-Browser"] = summary.browser;
    return h;
  }

  setToken(token: string | null): void {
    this.token = token;
    if (this.mode === "http") {
      realtimeSync.configure(this.baseUrl, token);
    }
  }

  async call<T>(
    promise: Promise<{ data?: T; error?: unknown; response?: Response }>,
  ): Promise<T> {
    const res = await promise;
    if (res.error) {
      throw new ApiRequestError(res.response?.status || 500, res.error);
    }
    return unwrapHttpResponse<T>(res.data);
  }

  async requestJson<T>(
    method: "GET" | "POST",
    path: string,
    body?: unknown,
    isRetry = false,
  ): Promise<T> {
    const headers: Record<string, string> = this.buildRequestHeaders();
    if (body !== undefined) {
      headers["Content-Type"] = "application/json";
    }
    const response = await this.transportFetch(`${this.baseUrl}${path}`, {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    const text = await response.text();
    let parsed: unknown = null;
    if (text) {
      try {
        parsed = JSON.parse(text);
      } catch {
        parsed = text;
      }
    }
    if (
      response.status === 401 &&
      !isRetry &&
      !path.includes("/api/v1/auth/")
    ) {
      const parsedObj =
        typeof parsed === "object" && parsed !== null
          ? (parsed as Record<string, unknown>)
          : {};
      const nextToken = await invokeSessionRecovery({
        status: response.status,
        url: `${this.baseUrl}${path}`,
        code: typeof parsedObj.code === "string" ? parsedObj.code : undefined,
        message:
          typeof parsedObj.message === "string" ? parsedObj.message : undefined,
        errorBody: parsed,
      });
      if (nextToken) {
        this.setToken(nextToken);
        notifyTokenUpdated(nextToken);
        return this.requestJson<T>(method, path, body, true);
      }
    }
    if (!response.ok) {
      throw new ApiRequestError(response.status, parsed ?? response.statusText);
    }
    return unwrapHttpResponse<T>(parsed);
  }

  async requestBlob(
    method: "GET" | "POST",
    path: string,
    body?: unknown,
    isRetry = false,
  ): Promise<Uint8Array> {
    const headers: Record<string, string> = this.buildRequestHeaders();
    if (body !== undefined) {
      headers["Content-Type"] = "application/json";
    }
    const response = await this.transportFetch(`${this.baseUrl}${path}`, {
      method,
      headers,
      body: body !== undefined ? JSON.stringify(body) : undefined,
    });
    if (
      response.status === 401 &&
      !isRetry &&
      !path.includes("/api/v1/auth/")
    ) {
      const nextToken = await invokeSessionRecovery({
        status: response.status,
        url: `${this.baseUrl}${path}`,
      });
      if (nextToken) {
        this.setToken(nextToken);
        notifyTokenUpdated(nextToken);
        return this.requestBlob(method, path, body, true);
      }
    }
    if (!response.ok) {
      let errBody: unknown = response.statusText;
      try {
        errBody = await response.json();
      } catch {
        // fallback to statusText
      }
      throw new ApiRequestError(response.status, errBody);
    }
    return new Uint8Array(await response.arrayBuffer());
  }

  async invokeDesktop<T>(
    command: string,
    args?: Record<string, unknown>,
  ): Promise<T> {
    const res = await invokeDesktopCommand<unknown>(command, args);
    return unwrapHttpResponse<T>(res);
  }

  async fetchApi<T>(path: string, options: RequestInit = {}): Promise<T> {
    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      ...(options.headers as Record<string, string>),
    };
    if (this.token) {
      headers["Authorization"] = `Bearer ${this.token}`;
    }
    const res = await this.transportFetch(`${this.baseUrl}${path}`, {
      ...options,
      headers,
    });
    if (!res.ok) {
      let errBody;
      try {
        errBody = await res.json();
      } catch {
        errBody = { message: res.statusText };
      }
      throw new ApiRequestError(res.status, errBody);
    }
    return unwrapHttpResponse<T>(await res.json());
  }
}
