/**
 * @module @orbis/mobile/components/finance/mobile-payment-sheet
 *
 * Dedicated, Zod-validated Payment Sheet for Orbis Mobile.
 * Supports organization-enabled electronic payment gateways including
 * Apple Pay (iOS), Google Pay (Android), Mada, and Credit Cards.
 */

import { createMobilePaymentCheckoutSchema } from "@orbis/schemas";
import { useMutation } from "@tanstack/react-query";
import React, { useEffect, useMemo } from "react";
import { View } from "react-native";
import {
  PaymentAmountHero,
  PaymentMethodSelector,
  PaymentWalletNotice,
} from "@/components/finance/payment-sheet-parts";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerScrollView,
} from "@/components/ui/drawer";
import { Input } from "@/components/ui/input";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import { useFormValidation } from "@/hooks/use-form-validation";
import { api } from "@/lib/api/client";
import {
  getPaymentCallbackUrl,
  openMobilePaymentGateway,
  type MobilePaymentMethod,
} from "@/lib/finance/mobile-gateway";
import { useI18n } from "@/lib/i18n";

export interface MobilePaymentSheetProps {
  visible: boolean;
  onClose: () => void;
  studentId: string;
  feeId: string;
  feeTitle: string;
  feeCategory?: string | null;
  amountLabel: string;
  methods: readonly MobilePaymentMethod[];
  onPaymentFinished: () => void;
}

export function MobilePaymentSheet({
  visible,
  onClose,
  studentId,
  feeId,
  feeTitle,
  feeCategory,
  amountLabel,
  methods,
  onPaymentFinished,
}: MobilePaymentSheetProps) {
  const { t } = useI18n();
  const toast = useToast();

  const checkoutSchema = useMemo(
    () =>
      createMobilePaymentCheckoutSchema({
        methodRequired: t("payment_method_required"),
        phoneInvalid: t("payment_phone_invalid"),
        notesTooLong: t("payment_notes_too_long"),
      }),
    [t],
  );

  const defaultMethodId = methods[0]?.id ?? "";

  const {
    values,
    errors,
    formError,
    setFormError,
    setValue,
    markTouched,
    validateAll,
    reset,
  } = useFormValidation({
    initialValues: {
      method: defaultMethodId,
      payer_phone: "",
      notes: "",
    },
    validators: {
      method: (value) =>
        checkoutSchema.shape.method.safeParse(value).error?.issues[0]
          ?.message ?? null,
      payer_phone: (value) =>
        checkoutSchema.shape.payer_phone.safeParse(value).error?.issues[0]
          ?.message ?? null,
      notes: (value) =>
        checkoutSchema.shape.notes.safeParse(value).error?.issues[0]?.message ??
        null,
    },
  });

  useEffect(() => {
    if (visible) {
      reset({
        method: methods[0]?.id ?? "",
        payer_phone: "",
        notes: "",
      });
    }
  }, [visible, feeId, methods, reset]);

  const checkoutMutation = useMutation({
    mutationFn: async (parsed: {
      method: string;
      payer_phone: string;
      notes: string;
    }) => {
      const callbackUrl = getPaymentCallbackUrl();
      const res = await api.createMobileCheckout({
        body: {
          student_id: studentId,
          fee_id: feeId,
          method: parsed.method,
          success_url: callbackUrl,
          cancel_url: callbackUrl,
        },
        throwOnError: true,
      });

      const raw = res.data as
        | { data?: { checkout_url?: string }; checkout_url?: string }
        | undefined;
      return raw?.data ?? raw ?? {};
    },
    onSuccess: async (result) => {
      if (!result.checkout_url) {
        toast.info(t("payment_session_created"));
        onClose();
        onPaymentFinished();
        return;
      }

      const gatewayResult = await openMobilePaymentGateway(result.checkout_url);
      if (gatewayResult.status === "invalid_url") {
        setFormError(t("payment_gateway_invalid"));
        return;
      }

      onClose();
      onPaymentFinished();
      if (gatewayResult.status === "completed") {
        toast.success(t("payment_gateway_returned"));
      }
    },
    onError: (err) => {
      setFormError(err instanceof Error ? err.message : t("common_error"));
    },
  });

  const handleSubmit = () => {
    if (!validateAll()) return;
    const parsed = checkoutSchema.safeParse(values);
    if (!parsed.success) return;
    setFormError(null);
    checkoutMutation.mutate(parsed.data);
  };

  return (
    <Drawer visible={visible} onClose={onClose}>
      <DrawerContent>
        <DrawerScrollView contentContainerClassName="gap-4 px-5 pb-6 pt-2">
          <PaymentAmountHero
            amountLabel={amountLabel}
            feeTitle={feeTitle}
            category={feeCategory}
          />

          <PaymentMethodSelector
            methods={methods}
            selectedMethodId={values.method}
            error={errors.method}
            onSelect={(id) => {
              setValue("method", id);
              markTouched("method");
            }}
          />

          <PaymentWalletNotice methodId={values.method} />

          <Input
            label={t("payment_phone_label")}
            value={values.payer_phone}
            onChangeText={(text) => setValue("payer_phone", text)}
            onBlur={() => markTouched("payer_phone")}
            error={errors.payer_phone ?? undefined}
            keyboardType="phone-pad"
            placeholder="+967..."
          />

          <Input
            label={t("payment_notes_label")}
            value={values.notes}
            onChangeText={(text) => setValue("notes", text)}
            onBlur={() => markTouched("notes")}
            error={errors.notes ?? undefined}
            maxLength={200}
          />

          {formError ? (
            <Text
              accessibilityRole="alert"
              className="text-start text-xs font-medium text-destructive"
            >
              {formError}
            </Text>
          ) : null}

          <View className="flex-row gap-2.5 pt-1">
            <Button
              title={t("common_cancel")}
              variant="outline"
              onPress={onClose}
              style={{ flex: 1 }}
            />
            <Button
              title={
                values.method.toLowerCase() === "apple_pay"
                  ? t("payment_pay_apple")
                  : values.method.toLowerCase() === "google_pay"
                    ? t("payment_pay_google")
                    : t("payment_proceed")
              }
              onPress={handleSubmit}
              loading={checkoutMutation.isPending}
              style={{ flex: 1 }}
            />
          </View>
        </DrawerScrollView>
      </DrawerContent>
    </Drawer>
  );
}
