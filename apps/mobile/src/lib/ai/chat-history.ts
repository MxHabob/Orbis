/**
 * @module @orbis/mobile/lib/ai/chat-history
 *
 * Persistent local storage & background request manager for Orbis AI
 * conversations (SQLite on native, localStorage on web).
 * Ensures in-flight AI requests complete and persist even if the sheet is closed.
 */

import { Platform } from "react-native";
import Constants, { ExecutionEnvironment } from "expo-constants";
import * as Crypto from "expo-crypto";
import * as SecureStore from "expo-secure-store";
import * as SQLite from "expo-sqlite";
import type { ChatMessageItem } from "@/components/ai/chat-message-bubble";
import { api, type AiChatResponse, type AiMessage } from "@/lib/api";

export interface AiChatThread {
  id: string;
  title: string;
  updatedAt: string;
  messages: ChatMessageItem[];
}

const DB_NAME = "orbis-ai-history-encrypted.db";
const AI_KEY_STORAGE_KEY = "orbis_ai_history_encryption_key";
const isExpoGo =
  Constants.executionEnvironment === ExecutionEnvironment.StoreClient;
const MAX_THREADS = 30;
let dbPromise: Promise<SQLite.SQLiteDatabase | null> | undefined;
const memoryThreadsFallback = new Map<string, AiChatThread[]>();
const memoryActiveThreadFallback = new Map<string, string>();

const listeners = new Set<() => void>();
const pendingThreads = new Set<string>();

function pendingKey(scopeKey: string, threadId: string): string {
  return `${scopeKey}::${threadId}`;
}

function notifyListeners(): void {
  listeners.forEach((cb) => cb());
}

export function subscribeAiHistory(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function isAiThreadPending(scopeKey: string, threadId: string): boolean {
  return pendingThreads.has(pendingKey(scopeKey, threadId));
}

export function isAnyAiPending(scopeKey?: string): boolean {
  if (!scopeKey) return pendingThreads.size > 0;
  const prefix = `${scopeKey}::`;
  for (const key of pendingThreads) {
    if (key.startsWith(prefix)) return true;
  }
  return false;
}

async function getDb(): Promise<SQLite.SQLiteDatabase | null> {
  if (!dbPromise) {
    dbPromise = (async () => {
      if (isExpoGo || !(await SecureStore.isAvailableAsync())) {
        return null;
      }
      const db = await SQLite.openDatabaseAsync(DB_NAME);
      let encryptionKey = await SecureStore.getItemAsync(AI_KEY_STORAGE_KEY);
      if (!encryptionKey || !/^[\da-f]{64}$/i.test(encryptionKey)) {
        const bytes = await Crypto.getRandomBytesAsync(32);
        encryptionKey = Array.from(bytes, (byte) =>
          byte.toString(16).padStart(2, "0"),
        ).join("");
        await SecureStore.setItemAsync(AI_KEY_STORAGE_KEY, encryptionKey, {
          keychainAccessible: SecureStore.WHEN_UNLOCKED_THIS_DEVICE_ONLY,
        });
      }
      try {
        await db.execAsync(`PRAGMA key = "x'${encryptionKey}'";`);
        const cipherRow = await db.getFirstAsync<{ cipher_version?: string }>(
          "PRAGMA cipher_version;",
        );
        if (!cipherRow?.cipher_version) {
          await db.closeAsync();
          return null;
        }
      } catch {
        await db.closeAsync().catch(() => {});
        return null;
      }
      await db.execAsync(
        "CREATE TABLE IF NOT EXISTS ai_threads (scope_key TEXT PRIMARY KEY, payload TEXT NOT NULL);",
      );
      return db;
    })();
  }
  return dbPromise;
}

function storageKey(scopeKey: string): string {
  return `orbis.ai.threads.${scopeKey}`;
}

function activeThreadKey(scopeKey: string): string {
  return `orbis.ai.active_thread.${scopeKey}`;
}

export async function loadAiThreads(scopeKey: string): Promise<AiChatThread[]> {
  if (!scopeKey) return [];
  try {
    if (Platform.OS === "web") {
      if (typeof window === "undefined") return [];
      const raw = window.localStorage.getItem(storageKey(scopeKey));
      return raw ? (JSON.parse(raw) as AiChatThread[]) : [];
    }
    const db = await getDb();
    if (!db) {
      return memoryThreadsFallback.get(scopeKey) ?? [];
    }
    const row = await db.getFirstAsync<{ payload: string }>(
      "SELECT payload FROM ai_threads WHERE scope_key = ?;",
      [scopeKey],
    );
    if (!row?.payload) return [];
    const parsed = JSON.parse(row.payload) as AiChatThread[];
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

export async function saveAiThreads(
  scopeKey: string,
  threads: AiChatThread[],
): Promise<void> {
  if (!scopeKey) return;
  const trimmed = threads.slice(0, MAX_THREADS);
  const payload = JSON.stringify(trimmed);
  try {
    if (Platform.OS === "web") {
      if (typeof window !== "undefined") {
        window.localStorage.setItem(storageKey(scopeKey), payload);
      }
      return;
    }
    const db = await getDb();
    if (!db) {
      memoryThreadsFallback.set(scopeKey, trimmed);
      return;
    }
    await db.runAsync(
      "INSERT INTO ai_threads (scope_key, payload) VALUES (?, ?) ON CONFLICT(scope_key) DO UPDATE SET payload = excluded.payload;",
      [scopeKey, payload],
    );
  } catch {
    // Non-blocking local persistence failure
  }
}

export async function loadActiveAiThreadId(
  scopeKey: string,
): Promise<string | null> {
  if (!scopeKey) return null;
  try {
    const key = activeThreadKey(scopeKey);
    if (Platform.OS === "web") {
      return typeof window !== "undefined"
        ? window.localStorage.getItem(key)
        : null;
    }
    const db = await getDb();
    if (!db) {
      return memoryActiveThreadFallback.get(scopeKey) ?? null;
    }
    const row = await db.getFirstAsync<{ payload: string }>(
      "SELECT payload FROM ai_threads WHERE scope_key = ?;",
      [key],
    );
    return row?.payload || null;
  } catch {
    return null;
  }
}

export async function saveActiveAiThreadId(
  scopeKey: string,
  threadId: string | null,
): Promise<void> {
  if (!scopeKey) return;
  try {
    const key = activeThreadKey(scopeKey);
    if (Platform.OS === "web") {
      if (typeof window !== "undefined") {
        if (threadId) window.localStorage.setItem(key, threadId);
        else window.localStorage.removeItem(key);
      }
      return;
    }
    const db = await getDb();
    if (!db) {
      if (threadId) memoryActiveThreadFallback.set(scopeKey, threadId);
      else memoryActiveThreadFallback.delete(scopeKey);
      return;
    }
    if (threadId) {
      await db.runAsync(
        "INSERT INTO ai_threads (scope_key, payload) VALUES (?, ?) ON CONFLICT(scope_key) DO UPDATE SET payload = excluded.payload;",
        [key, threadId],
      );
    } else {
      await db.runAsync("DELETE FROM ai_threads WHERE scope_key = ?;", [key]);
    }
  } catch {
    // Non-blocking
  }
}

export function upsertAiThread(
  threads: AiChatThread[],
  threadId: string,
  messages: ChatMessageItem[],
): AiChatThread[] {
  if (messages.length === 0) return threads;
  const firstUserMsg = messages.find((m) => m.role === "user");
  const rawTitle = firstUserMsg?.content.trim() || "Orbis AI";
  const title = rawTitle.length > 56 ? `${rawTitle.slice(0, 56)}…` : rawTitle;
  const nextThread: AiChatThread = {
    id: threadId,
    title,
    updatedAt:
      messages[messages.length - 1]?.createdAt ?? new Date().toISOString(),
    messages,
  };
  const filtered = threads.filter((t) => t.id !== threadId);
  return [nextThread, ...filtered].slice(0, MAX_THREADS);
}

/**
 * Sends an AI chat request in the background so it completes and persists
 * even if the user closes the sheet while waiting for a reply.
 */
export async function runAiRequestInBackground(params: {
  scopeKey: string;
  threadId: string;
  history: ChatMessageItem[];
  errorFallback: string;
}): Promise<void> {
  const { scopeKey, threadId, history, errorFallback } = params;
  const key = pendingKey(scopeKey, threadId);
  if (pendingThreads.has(key)) return;

  pendingThreads.add(key);
  await saveActiveAiThreadId(scopeKey, threadId);
  const existingThreads = await loadAiThreads(scopeKey);
  await saveAiThreads(
    scopeKey,
    upsertAiThread(existingThreads, threadId, history),
  );
  notifyListeners();

  const apiMessages: AiMessage[] = history
    .filter((msg) => !msg.isError)
    .map((msg) => ({
      role: msg.role,
      content: msg.content,
      created_at: msg.createdAt,
    }));

  try {
    const rawResponse = await api.chat({
      body: {
        messages: apiMessages,
        ui_context: {
          route: "/(app)/ai-chat",
          screen: "ai_chat",
        },
      },
      throwOnError: true,
    });
    let unwrapped: unknown = rawResponse;
    while (
      typeof unwrapped === "object" &&
      unwrapped !== null &&
      "data" in unwrapped
    ) {
      unwrapped = (unwrapped as { data: unknown }).data;
    }
    const res = unwrapped as AiChatResponse;
    const assistantMsg: ChatMessageItem = {
      id: `assistant-${Date.now()}`,
      role: "assistant",
      content: res.response,
      createdAt: new Date().toISOString(),
      executedTools: res.executed_tools,
      proposedActions: res.proposed_actions,
    };
    const latestThreads = await loadAiThreads(scopeKey);
    const updated = upsertAiThread(latestThreads, threadId, [
      ...history,
      assistantMsg,
    ]);
    await saveAiThreads(scopeKey, updated);
  } catch (error: unknown) {
    const errorMessage = error instanceof Error ? error.message : errorFallback;
    const errorMsg: ChatMessageItem = {
      id: `error-${Date.now()}`,
      role: "assistant",
      content: errorMessage,
      createdAt: new Date().toISOString(),
      isError: true,
    };
    const latestThreads = await loadAiThreads(scopeKey);
    const updated = upsertAiThread(latestThreads, threadId, [
      ...history,
      errorMsg,
    ]);
    await saveAiThreads(scopeKey, updated);
  } finally {
    pendingThreads.delete(key);
    notifyListeners();
  }
}
