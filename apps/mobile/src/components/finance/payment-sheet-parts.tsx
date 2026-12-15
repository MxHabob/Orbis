/**
 * @module @orbis/mobile/components/finance/payment-sheet-parts
 *
 * Modular, memoized UI sub-components for MobilePaymentSheet:
 * - PaymentAmountHero: Centered amount due & fee description
 * - PaymentMethodSelector: Organization-enabled electronic gateway selector
 * - PaymentWalletNotice: Native Apple Pay / Google Pay handoff notice
 */

import { CreditCard, ShieldCheck } from "@orbis/icons/native";
import React, { memo } from "react";
import { Platform, Pressable, View } from "react-native";
import { Badge } from "@/components/ui/badge";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import type { MobilePaymentMethod } from "@/lib/finance/mobile-gateway";
import { useI18n } from "@/lib/i18n";

export interface PaymentAmountHeroProps {
  amountLabel: string;
  feeTitle: string;
  category?: string | null;
}

export const PaymentAmountHero = memo(function PaymentAmountHero({
  amountLabel,
  feeTitle,
  category,
}: PaymentAmountHeroProps) {
  const { t } = useI18n();

  return (
    <View className="items-center gap-1.5 border-b border-border/50 pb-4">
      <Text className="text-xs font-medium text-muted-foreground">
        {t("student_fee_balance")}
      </Text>
      <Text className="text-center font-mono text-3xl font-bold tracking-tight text-foreground">
        {amountLabel}
      </Text>
      <View className="flex-row items-center gap-2 pt-0.5">
        <Text className="text-center text-sm font-semibold text-foreground">
          {feeTitle}
        </Text>
        {category ? (
          <Badge variant="outline" size="sm">
            {category}
          </Badge>
        ) : null}
      </View>
    </View>
  );
});

export interface PaymentMethodSelectorProps {
  methods: readonly MobilePaymentMethod[];
  selectedMethodId: string;
  error?: string | null;
  onSelect: (methodId: string) => void;
}

export const PaymentMethodSelector = memo(function PaymentMethodSelector({
  methods,
  selectedMethodId,
  error,
  onSelect,
}: PaymentMethodSelectorProps) {
  const theme = useTheme();
  const { t, isArabic } = useI18n();

  const resolveLabel = (method: MobilePaymentMethod) => {
    const id = method.id.toLowerCase();
    if (id === "apple_pay") return "Apple Pay";
    if (id === "google_pay") return "Google Pay";
    return isArabic
      ? method.display_name_ar || method.display_name
      : method.display_name;
  };

  return (
    <View className="gap-2">
      <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
        {t("payment_method_label")}
      </Text>

      <View className="gap-2">
        {methods.map((method) => {
          const isSelected = selectedMethodId === method.id;
          const isWallet =
            method.id.toLowerCase() === "apple_pay" ||
            method.id.toLowerCase() === "google_pay";

          return (
            <Pressable
              key={method.id}
              accessibilityRole="radio"
              accessibilityState={{ selected: isSelected }}
              onPress={() => onSelect(method.id)}
              className="min-h-12 flex-row items-center justify-between rounded-md border px-3.5 py-2.5 active:opacity-80"
              style={{
                borderColor: isSelected ? theme.primary : theme.border,
                backgroundColor: isSelected ? `${theme.primary}12` : theme.card,
              }}
            >
              <View className="flex-1 flex-row items-center gap-2.5">
                <CreditCard
                  size={18}
                  color={isSelected ? theme.primary : theme.mutedForeground}
                />
                <View className="flex-1">
                  <Text
                    className="text-start text-sm font-semibold"
                    style={{
                      color: isSelected ? theme.primary : theme.foreground,
                    }}
                  >
                    {resolveLabel(method)}
                  </Text>
                  {isWallet ? (
                    <Text className="text-start text-xs text-muted-foreground">
                      {Platform.OS === "ios"
                        ? t("payment_wallet_ios_sub")
                        : t("payment_wallet_android_sub")}
                    </Text>
                  ) : null}
                </View>
              </View>

              <View
                className="h-5 w-5 items-center justify-center rounded-full border"
                style={{
                  borderColor: isSelected ? theme.primary : theme.border,
                }}
              >
                {isSelected ? (
                  <View
                    className="h-2.5 w-2.5 rounded-full"
                    style={{ backgroundColor: theme.primary }}
                  />
                ) : null}
              </View>
            </Pressable>
          );
        })}
      </View>

      {error ? (
        <Text
          accessibilityRole="alert"
          className="text-start text-xs font-medium text-destructive"
        >
          {error}
        </Text>
      ) : null}
    </View>
  );
});

export interface PaymentWalletNoticeProps {
  methodId: string;
}

export const PaymentWalletNotice = memo(function PaymentWalletNotice({
  methodId,
}: PaymentWalletNoticeProps) {
  const theme = useTheme();
  const { t } = useI18n();
  const normalized = methodId.toLowerCase();

  if (normalized !== "apple_pay" && normalized !== "google_pay") {
    return null;
  }

  return (
    <View className="flex-row items-center gap-2.5 rounded-md border border-border bg-muted/40 px-3 py-2.5">
      <ShieldCheck size={16} color={theme.primary} />
      <Text className="flex-1 text-start text-xs leading-relaxed text-muted-foreground">
        {Platform.OS === "ios"
          ? t("payment_wallet_ios_notice")
          : t("payment_wallet_android_notice")}
      </Text>
    </View>
  );
});
