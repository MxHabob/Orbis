export const handleError = ({
  error,
  event,
  message,
}: {
  error: unknown;
  event: { url: URL };
  message: string;
}) => {
  console.error("[Orbis] Unhandled client error:", {
    url: event.url.pathname,
    error,
  });

  const detail =
    error instanceof Error && error.message.trim()
      ? error.message.trim()
      : message;

  return {
    message: detail || "Unexpected client error",
  };
};
