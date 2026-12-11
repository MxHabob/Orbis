/**
 * @module @orbis/mobile/hooks/use-notifications-stream
 *
 * Real-time SSE notification listener for Orbis Mobile.
 * Connects to `/api/v1/notifications/stream`, listens for live notifications,
 * invalidates React Query caches, updates unread count, and presents in-app toasts.
 */

import { useEffect, useRef } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useAuth } from "@/lib/api/auth-context";
import { queryKeys } from "@/lib/api/query-keys";
import type { NotificationDto } from "@/lib/api/types";
import { useToast } from "@/components/ui/toast";
import { useI18n } from "@/lib/i18n";
import { subscribeToNetworkStatus } from "@/lib/network/online-manager";

export function useNotificationsStream(): void {
  const {
    isAuthenticated,
    selectedInstitution,
    token,
    isInitializing,
    requiresMfaEnrollment,
  } = useAuth();
  const endpoint = selectedInstitution?.endpoint_url;
  const queryClient = useQueryClient();
  const toast = useToast();
  const { isArabic } = useI18n();

  const isArabicRef = useRef(isArabic);
  useEffect(() => {
    isArabicRef.current = isArabic;
  }, [isArabic]);

  useEffect(() => {
    if (
      !isAuthenticated ||
      isInitializing ||
      !endpoint ||
      requiresMfaEnrollment
    )
      return;

    let isCancelled = false;
    let xhr: XMLHttpRequest | null = null;
    let reconnectTimeout: ReturnType<typeof setTimeout> | null = null;
    let retryDelay = 2000;
    const MAX_RETRY_DELAY = 30000;

    const scheduleReconnect = () => {
      if (isCancelled) return;
      if (xhr) {
        const previous = xhr;
        xhr = null;
        previous.abort();
      }
      if (reconnectTimeout) {
        clearTimeout(reconnectTimeout);
      }
      reconnectTimeout = setTimeout(() => {
        retryDelay = Math.min(retryDelay * 1.5, MAX_RETRY_DELAY);
        void connect();
      }, retryDelay);
    };

    const connect = async () => {
      if (isCancelled) return;

      if (!token || isCancelled) return;

      try {
        const streamUrl = `${endpoint.replace(/\/+$/, "")}/api/v1/notifications/stream`;
        xhr = new XMLHttpRequest();
        xhr.open("GET", streamUrl, true);
        xhr.setRequestHeader("Accept", "text/event-stream");
        xhr.setRequestHeader("Authorization", `Bearer ${token}`);

        let lastIndex = 0;
        let pending = "";

        xhr.onprogress = () => {
          if (isCancelled || !xhr) return;
          retryDelay = 2000; // Reset retry delay on active progress

          const text = xhr.responseText;
          const chunk = text.slice(lastIndex);
          lastIndex = text.length;

          const messages = (pending + chunk).split(/\r?\n\r?\n/);
          pending = messages.pop() ?? "";
          for (const message of messages) {
            const lines = message.split(/\r?\n/);
            let eventType = "message";
            const data: string[] = [];

            for (const line of lines) {
              if (line.startsWith("event:")) {
                eventType = line.slice(6).trim();
              } else if (line.startsWith("data:")) {
                data.push(line.slice(5).replace(/^ /, ""));
              }
            }

            if (eventType === "notification" && data.length > 0) {
              try {
                const notif = JSON.parse(data.join("\n")) as NotificationDto;
                // Invalidate query caches
                void queryClient.invalidateQueries({
                  queryKey: queryKeys.notifications.all,
                });

                if (notif.source_event === "GuardianPaymentConfirmed") {
                  void queryClient.invalidateQueries({
                    queryKey: queryKeys.finance.all,
                  });
                }

                // Display toast
                const title =
                  isArabicRef.current && notif.title_ar
                    ? notif.title_ar
                    : notif.title;
                toast.info(title);
              } catch {
                // Ignore malformed chunk
              }
            }
          }
        };

        xhr.onerror = () => {
          scheduleReconnect();
        };

        xhr.onreadystatechange = () => {
          if (!xhr) return;
          if (xhr.readyState === 4 && !isCancelled) {
            // Connection closed by server or error, schedule reconnect
            scheduleReconnect();
          }
        };

        xhr.send();
      } catch {
        scheduleReconnect();
      }
    };

    const unsubscribeNetwork = subscribeToNetworkStatus((status) => {
      if (status.isOnline && !xhr) {
        retryDelay = 2000;
        void connect();
      }
    });

    void connect();

    return () => {
      isCancelled = true;
      if (reconnectTimeout) {
        clearTimeout(reconnectTimeout);
      }
      if (xhr) {
        const previous = xhr;
        xhr = null;
        previous.abort();
      }
      unsubscribeNetwork();
    };
  }, [
    endpoint,
    isInitializing,
    isAuthenticated,
    queryClient,
    toast,
    token,
    requiresMfaEnrollment,
  ]);
}
