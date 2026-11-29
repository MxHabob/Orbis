import type { AuthRecoveryContext } from "@orbis/sdk";

export type SessionRecoveryHandler = (
  context: AuthRecoveryContext,
) => Promise<string | null>;

type TokenUpdatedListener = (token: string) => void;

let recoveryHandler: SessionRecoveryHandler | null = null;
const tokenUpdatedListeners = new Set<TokenUpdatedListener>();

export function registerSessionRecoveryHandler(
  handler: SessionRecoveryHandler | null,
): void {
  recoveryHandler = handler;
}

export function subscribeTokenUpdated(
  listener: TokenUpdatedListener,
): () => void {
  tokenUpdatedListeners.add(listener);
  return () => tokenUpdatedListeners.delete(listener);
}

export function registerTokenUpdatedHandler(
  handler: TokenUpdatedListener | null,
): void {
  tokenUpdatedListeners.clear();
  if (handler) tokenUpdatedListeners.add(handler);
}

export async function invokeSessionRecovery(
  context: AuthRecoveryContext,
): Promise<string | null> {
  if (!recoveryHandler) return null;
  return recoveryHandler(context);
}

export function notifyTokenUpdated(token: string): void {
  for (const listener of tokenUpdatedListeners) {
    listener(token);
  }
}
