/**
 * @module @orbis/mobile/lib/finance/mobile-gateway
 *
 * Platform-aware mobile electronic payment gateway integration.
 * - Filters organization-enabled gateway methods by OS (Apple Pay on iOS, Google Pay on Android)
 * - Launches hosted gateway sessions via `expo-web-browser` (`ASWebAuthenticationSession` /
 *   Chrome Custom Tabs) so Apple Pay & Google Pay native wallet sheets work securely.
 */

import * as Linking from "expo-linking";
import * as WebBrowser from "expo-web-browser";
import { Platform } from "react-native";
import { normalizeWebUrl } from "@/lib/web-urls";

export type MobilePaymentMethod = {
  id: string;
  provider_id: string;
  display_name: string;
  display_name_ar?: string | null;
  supports_checkout_link: boolean;
};

export type GatewayLaunchResult = {
  status: "completed" | "cancelled" | "dismissed" | "invalid_url";
  callbackUrl?: string;
};

export function filterPaymentMethodsForPlatform(
  methods: readonly MobilePaymentMethod[],
): MobilePaymentMethod[] {
  return methods.filter((method) => {
    const id = method.id.toLowerCase();
    if (id === "apple_pay") return Platform.OS === "ios";
    if (id === "google_pay") return Platform.OS === "android";
    return true;
  });
}

export function getPaymentCallbackUrl(): string {
  return Linking.createURL("payment-callback");
}

export async function openMobilePaymentGateway(
  rawCheckoutUrl: string,
): Promise<GatewayLaunchResult> {
  const normalizedUrl = normalizeWebUrl(rawCheckoutUrl, {
    allowHttp: __DEV__,
  });
  if (!normalizedUrl) {
    return { status: "invalid_url" };
  }

  const returnUrl = getPaymentCallbackUrl();

  try {
    const result = await WebBrowser.openAuthSessionAsync(
      normalizedUrl,
      returnUrl,
      {
        preferEphemeralSession: false,
        showTitle: true,
        enableBarCollapsing: true,
      },
    );

    if (result.type === "success") {
      return { status: "completed", callbackUrl: result.url };
    }
    if (result.type === "cancel") {
      return { status: "cancelled" };
    }
    return { status: "dismissed" };
  } catch {
    const fallback = await WebBrowser.openBrowserAsync(normalizedUrl);
    if (fallback.type === "cancel") {
      return { status: "cancelled" };
    }
    return { status: "dismissed" };
  }
}
