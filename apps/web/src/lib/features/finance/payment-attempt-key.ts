import type { ProcessPaymentRequest } from "$lib/api/types";

export async function paymentRequestFingerprint(
  request: ProcessPaymentRequest,
) {
  const payload = JSON.stringify({ ...request, idempotency_key: undefined });
  const digest = await crypto.subtle.digest(
    "SHA-256",
    new TextEncoder().encode(payload),
  );
  return Array.from(new Uint8Array(digest), (byte) =>
    byte.toString(16).padStart(2, "0"),
  ).join("");
}

export async function gatewayAttemptStorageKey(
  orgId: string,
  userId: string | null | undefined,
  request: ProcessPaymentRequest,
) {
  const fingerprint = await paymentRequestFingerprint({
    ...request,
    source: undefined,
  });
  return `orbis:gateway-payment:${orgId}:${userId ?? ""}:${fingerprint}`;
}

export function persistentGatewayAttempt(key: string): string {
  const existing = localStorage.getItem(key);
  if (existing) return existing;
  const id = crypto.randomUUID();
  localStorage.setItem(key, id);
  return id;
}

export async function gatewayAttemptMessage(
  id: string,
): Promise<string | undefined> {
  const { api } = await import("$lib/api");
  const m = await import("$lib/paraglide/messages");
  const result = await api.gatewayPaymentStatus(id).catch(() => undefined);
  switch (result?.status) {
    case "completed":
      return m.finance_gateway_status_completed();
    case "failed":
      return m.finance_gateway_status_review({ id });
    case "pending":
    case "processing":
      return m.finance_gateway_status_pending({ id });
    default:
      return undefined;
  }
}
