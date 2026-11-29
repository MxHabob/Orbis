import type { AuthRecoveryContext, SessionMetadataDto } from "@orbis/sdk";

type SessionInvalidationListener = () => void;
type ReauthListener = (request: {
  context: AuthRecoveryContext;
  resolve: (token: string | null) => void;
}) => void;
type TokensUpdatedListener = (payload: {
  token: string;
  refreshToken: string | null;
  session: SessionMetadataDto | null;
}) => void;

export interface SessionIdentity {
  orgId: string;
  userId: string;
}

const sessionInvalidationListeners = new Set<SessionInvalidationListener>();
const sessionEndedListeners = new Set<(identity: SessionIdentity) => void>();
const reauthListeners = new Set<ReauthListener>();
const tokensUpdatedListeners = new Set<TokensUpdatedListener>();

let pendingReauthPromise: Promise<string | null> | null = null;

export function subscribeToSessionInvalidation(
  listener: SessionInvalidationListener,
): () => void {
  sessionInvalidationListeners.add(listener);
  return () => sessionInvalidationListeners.delete(listener);
}

export function notifySessionInvalidated(): void {
  for (const listener of sessionInvalidationListeners) {
    listener();
  }
}

export function subscribeToSessionEnded(
  listener: (identity: SessionIdentity) => void,
): () => void {
  sessionEndedListeners.add(listener);
  return () => sessionEndedListeners.delete(listener);
}

export function notifySessionEnded(identity: SessionIdentity): void {
  for (const listener of sessionEndedListeners) {
    listener(identity);
  }
}

export function subscribeToTokensUpdated(
  listener: TokensUpdatedListener,
): () => void {
  tokensUpdatedListeners.add(listener);
  return () => tokensUpdatedListeners.delete(listener);
}

export function notifyTokensUpdated(payload: {
  token: string;
  refreshToken: string | null;
  session: SessionMetadataDto | null;
}): void {
  for (const listener of tokensUpdatedListeners) {
    listener(payload);
  }
}

export function subscribeToReauthRequired(
  listener: ReauthListener,
): () => void {
  reauthListeners.add(listener);
  return () => reauthListeners.delete(listener);
}

export function requestMobileReauth(
  context: AuthRecoveryContext,
): Promise<string | null> {
  if (reauthListeners.size === 0) {
    return Promise.resolve(null);
  }
  if (!pendingReauthPromise) {
    pendingReauthPromise = new Promise<string | null>((resolve) => {
      const done = (token: string | null) => {
        pendingReauthPromise = null;
        resolve(token);
      };
      for (const listener of reauthListeners) {
        listener({ context, resolve: done });
      }
    });
  }
  return pendingReauthPromise;
}
