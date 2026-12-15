import { Banknotes, CreditCard } from "@orbis/icons/native";
import { useQuery } from "@tanstack/react-query";
import { useFocusEffect, useLocalSearchParams } from "expo-router";
import React, { memo, useCallback, useMemo, useState } from "react";
import { Pressable, View } from "react-native";
import { MobilePaymentSheet } from "@/components/finance/mobile-payment-sheet";
import { StudentRecordLayout } from "@/components/student-record-layout";
import { Badge, type BadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerScrollView,
} from "@/components/ui/drawer";
import { EmptyState } from "@/components/ui/empty-state";
import { Text } from "@/components/ui/text";
import {
  type MobileStudentFeeItem,
  useFeeTotalsQuery,
  useLinkedStudentId,
  useMobileStudentStatementQuery,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import { useAuth } from "@/lib/api/auth-context";
import { api } from "@/lib/api/client";
import {
  filterPaymentMethodsForPlatform,
  type MobilePaymentMethod,
} from "@/lib/finance/mobile-gateway";
import { useI18n } from "@/lib/i18n";
import type { TranslationKey } from "@/lib/i18n/types";

const STATUS_LABELS: Record<string, TranslationKey> = {
  pending: "student_fee_pending",
  partially_paid: "student_fee_partially_paid",
  paid: "student_fee_paid",
  overdue: "student_fee_overdue",
  cancelled: "student_fee_cancelled",
  refunded: "student_fee_refunded",
};

const FIVE_MIN_MS = 5 * 60 * 1000;

function unwrapData<T>(raw: unknown): T | null {
  if (raw && typeof raw === "object" && "data" in raw) {
    return (raw as { data: T }).data;
  }
  return (raw as T) ?? null;
}

function feeStatusVariant(status: string): BadgeVariant {
  switch (status.toLowerCase()) {
    case "paid":
      return "success";
    case "overdue":
      return "destructive";
    case "pending":
      return "warning";
    case "partially_paid":
      return "info";
    default:
      return "secondary";
  }
}

interface FeeRowProps {
  fee: MobileStudentFeeItem;
  title: string;
  dueLabel: string;
  amountLabel: string;
  statusText: string;
  isFirst: boolean;
  onPress: (fee: MobileStudentFeeItem) => void;
}

const FeeRow = memo(function FeeRow({
  fee,
  title,
  dueLabel,
  amountLabel,
  statusText,
  isFirst,
  onPress,
}: FeeRowProps) {
  return (
    <Pressable
      accessibilityRole="button"
      accessibilityLabel={`${title}, ${amountLabel}, ${statusText}`}
      onPress={() => onPress(fee)}
      className={`min-h-16 flex-row items-center gap-three px-four py-3 active:bg-muted ${
        isFirst ? "" : "border-t border-border-subtle"
      }`}
    >
      <View className="min-w-0 flex-1 gap-one">
        <Text
          numberOfLines={1}
          className="text-start text-sm font-semibold text-foreground"
        >
          {title}
        </Text>
        <Text className="text-start text-xs text-muted-foreground">
          {dueLabel}
        </Text>
      </View>
      <View className="items-end gap-one">
        <Text className="font-mono text-end text-sm font-bold text-foreground">
          {amountLabel}
        </Text>
        <Badge variant={feeStatusVariant(fee.status)} size="sm">
          {statusText}
        </Badge>
      </View>
    </Pressable>
  );
});

export default function StudentFeesScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const theme = useTheme();
  const { orgId } = useAuth();
  const { t, l, formatDate, formatCurrency, formatNumber } = useI18n();
  const { studentId, isLinked, isResolving, identityMissing, retryIdentity } =
    useLinkedStudentId(typeof id === "string" ? id : undefined);

  const statementQuery = useMobileStudentStatementQuery(
    isLinked ? studentId : undefined,
  );

  const totals = useFeeTotalsQuery(studentId);

  const mobileMethodsQuery = useQuery({
    queryKey: ["mobile", orgId, "payment-methods"],
    enabled: isLinked && Boolean(orgId),
    staleTime: FIVE_MIN_MS,
    queryFn: async ({ signal }) => {
      const res = await api.listMobilePaymentMethods({ signal });
      return unwrapData<MobilePaymentMethod[]>(res.data) ?? [];
    },
  });

  const [selectedId, setSelectedId] = useState<string>();
  const [detailOpen, setDetailOpen] = useState(false);
  const [paySheetOpen, setPaySheetOpen] = useState(false);

  const fees = useMemo(
    () => statementQuery.data?.fees ?? [],
    [statementQuery.data?.fees],
  );
  const allPayments = useMemo(
    () => statementQuery.data?.payments ?? [],
    [statementQuery.data?.payments],
  );
  const selected = useMemo(
    () => fees.find((fee) => fee.id === selectedId),
    [fees, selectedId],
  );
  const selectedPayments = useMemo(
    () => (selected ? allPayments.filter((p) => p.fee_id === selected.id) : []),
    [allPayments, selected],
  );

  const platformMethods = useMemo(
    () => filterPaymentMethodsForPlatform(mobileMethodsQuery.data ?? []),
    [mobileMethodsQuery.data],
  );

  const currency =
    totals.data?.length === 1 ? totals.data[0].currency : undefined;

  const amount = useCallback(
    (value: number | string) =>
      currency
        ? formatCurrency(Number(value), currency)
        : formatNumber(Number(value)),
    [currency, formatCurrency, formatNumber],
  );

  const statusLabel = useCallback(
    (fee: MobileStudentFeeItem) =>
      t(STATUS_LABELS[fee.status.toLowerCase()] ?? "student_fee_pending"),
    [t],
  );

  const feeTitle = useCallback(
    (fee: MobileStudentFeeItem) =>
      l(fee.fee_template_name_ar, fee.fee_template_name) ||
      fee.fee_category ||
      t("student_fee"),
    [l, t],
  );

  const refetchStatement = statementQuery.refetch;
  const refetchTotals = totals.refetch;
  useFocusEffect(
    useCallback(() => {
      if (!studentId) return;
      void refetchStatement({ cancelRefetch: false });
      void refetchTotals({ cancelRefetch: false });
    }, [studentId, refetchStatement, refetchTotals]),
  );

  const refresh = useCallback(() => {
    void refetchStatement();
    void refetchTotals();
    void mobileMethodsQuery.refetch();
  }, [mobileMethodsQuery, refetchStatement, refetchTotals]);

  const openFeeDetail = useCallback((fee: MobileStudentFeeItem) => {
    setSelectedId(fee.id);
    setDetailOpen(true);
  }, []);

  const formatPaymentMethod = useCallback(
    (method: string) => {
      switch (method.toLowerCase()) {
        case "mada":
          return t("payment_method_mada");
        case "credit_card":
        case "card":
          return t("payment_method_card");
        case "apple_pay":
          return "Apple Pay";
        case "google_pay":
          return "Google Pay";
        case "bank_transfer":
          return t("payment_method_bank_transfer");
        case "cash":
          return t("payment_method_cash");
        case "check":
          return t("payment_method_check");
        default:
          return method;
      }
    },
    [t],
  );

  const isSelectedPayable =
    selected != null &&
    Number(selected.balance_due) > 0 &&
    !["paid", "cancelled", "refunded"].includes(selected.status.toLowerCase());

  return (
    <StudentRecordLayout
      title={t("student_fees")}
      isPending={isResolving || (isLinked && statementQuery.isPending)}
      isError={!isResolving && (!isLinked || statementQuery.isError)}
      errorTitle={identityMissing ? t("student_profile_missing") : undefined}
      errorDescription={
        isLinked || isResolving || identityMissing
          ? undefined
          : t("student_access_denied")
      }
      canRetry={isLinked || identityMissing}
      refreshing={statementQuery.isRefetching || totals.isRefetching}
      onRefresh={isLinked ? refresh : undefined}
      onRetry={() => {
        if (isLinked) refresh();
        else void retryIdentity();
      }}
    >
      {totals.data?.length ? (
        <View className="gap-one rounded-md border border-border bg-card px-four py-three">
          <View className="flex-row items-center gap-two">
            <CreditCard size={18} color={theme.mutedForeground} />
            <Text className="flex-1 text-start text-xs font-semibold uppercase tracking-wider text-muted-foreground">
              {t("student_total_balance_due")}
            </Text>
          </View>
          {totals.data.map((total) => (
            <Text
              key={total.currency}
              className="text-start text-2xl font-bold text-foreground"
            >
              {total.currency
                ? formatCurrency(Number(total.balance), total.currency)
                : formatNumber(Number(total.balance))}
            </Text>
          ))}
        </View>
      ) : null}

      {fees.length === 0 ? (
        <EmptyState
          title={t("student_no_fees")}
          icon={<Banknotes size={27} color={theme.mutedForeground} />}
        />
      ) : (
        <View className="overflow-hidden rounded-md border border-border bg-card">
          {fees.map((fee, index) => (
            <FeeRow
              key={fee.id}
              fee={fee}
              title={feeTitle(fee)}
              dueLabel={formatDate(fee.due_date)}
              amountLabel={amount(fee.balance_due)}
              statusText={statusLabel(fee)}
              isFirst={index === 0}
              onPress={openFeeDetail}
            />
          ))}
        </View>
      )}

      {/* Invoice Details Sheet (no header title) */}
      <Drawer
        visible={detailOpen && Boolean(selected)}
        onClose={() => setDetailOpen(false)}
      >
        <DrawerContent>
          {selected ? (
            <DrawerScrollView contentContainerClassName="gap-three px-five pb-six pt-2">
              <View className="items-center gap-1.5 pb-3">
                <Text className="text-xs font-medium text-muted-foreground">
                  {t("student_fee_balance")}
                </Text>
                <Text className="text-center font-mono text-3xl font-bold tracking-tight text-foreground">
                  {amount(selected.balance_due)}
                </Text>
                <View className="flex-row items-center gap-2 pt-0.5">
                  <Badge variant={feeStatusVariant(selected.status)} size="sm">
                    {statusLabel(selected)}
                  </Badge>
                  {selected.fee_category ? (
                    <Badge variant="outline" size="sm">
                      {selected.fee_category}
                    </Badge>
                  ) : null}
                </View>
                <Text className="mt-1 text-center text-sm font-semibold text-foreground">
                  {feeTitle(selected)}
                </Text>
              </View>

              <View>
                <InvoiceLine
                  label={t("student_invoice_original")}
                  value={amount(selected.original_amount)}
                />
                {Number(selected.discount_amount) > 0 ? (
                  <InvoiceLine
                    label={t("student_invoice_discount")}
                    value={`-${amount(selected.discount_amount)}`}
                  />
                ) : null}
                {Number(selected.tax_amount) > 0 ? (
                  <InvoiceLine
                    label={t("student_invoice_tax", {
                      rate: selected.tax_rate,
                    })}
                    value={amount(selected.tax_amount)}
                  />
                ) : null}
                <InvoiceLine
                  label={t("student_fee_amount")}
                  value={amount(selected.net_amount)}
                />
                <InvoiceLine
                  label={t("student_fee_paid_amount")}
                  value={amount(selected.paid_amount)}
                />
                <InvoiceLine
                  label={t("student_fee_due_date")}
                  value={formatDate(selected.due_date)}
                />
                <InvoiceLine
                  label={t("student_invoice_created_at")}
                  value={formatDate(selected.created_at)}
                />
              </View>

              <View className="gap-2 pt-2">
                <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                  {t("student_invoice_payments_title")}
                </Text>
                {selectedPayments.length === 0 ? (
                  <Text className="text-xs text-muted-foreground">
                    {t("student_invoice_payments_empty")}
                  </Text>
                ) : (
                  <View className="overflow-hidden rounded-md border border-border bg-card">
                    {selectedPayments.map((payment, idx) => (
                      <View
                        key={payment.id}
                        className={`flex-row items-center justify-between gap-3 px-3.5 py-2.5 ${
                          idx > 0 ? "border-t border-border/50" : ""
                        }`}
                      >
                        <View className="min-w-0 flex-1 gap-0.5">
                          <Text className="text-start text-xs font-semibold text-foreground">
                            {formatPaymentMethod(payment.method)}
                            {payment.receipt_number
                              ? ` · #${payment.receipt_number}`
                              : ""}
                          </Text>
                          <Text className="text-start text-xs text-muted-foreground">
                            {formatDate(payment.paid_at)}
                            {payment.payer_name
                              ? ` · ${payment.payer_name}`
                              : ""}
                          </Text>
                        </View>
                        <View className="items-end gap-0.5">
                          <Text className="font-mono text-xs font-bold text-foreground">
                            {amount(payment.amount)}
                          </Text>
                          <Text className="text-xs text-muted-foreground">
                            {payment.status}
                          </Text>
                        </View>
                      </View>
                    ))}
                  </View>
                )}
              </View>

              {isSelectedPayable && platformMethods.length > 0 ? (
                <View className="pt-2">
                  <Button
                    title={t("student_pay_invoice")}
                    onPress={() => {
                      setDetailOpen(false);
                      setPaySheetOpen(true);
                    }}
                    fullWidth
                  />
                </View>
              ) : null}
            </DrawerScrollView>
          ) : null}
        </DrawerContent>
      </Drawer>

      {/* Dedicated Zod-validated Payment Sheet */}
      {selected && studentId && platformMethods.length > 0 ? (
        <MobilePaymentSheet
          visible={paySheetOpen}
          onClose={() => setPaySheetOpen(false)}
          studentId={studentId}
          feeId={selected.id}
          feeTitle={feeTitle(selected)}
          feeCategory={selected.fee_category}
          amountLabel={amount(selected.balance_due)}
          methods={platformMethods}
          onPaymentFinished={refresh}
        />
      ) : null}
    </StudentRecordLayout>
  );
}

function InvoiceLine({ label, value }: { label: string; value: string }) {
  return (
    <View className="min-h-10 flex-row items-center justify-between gap-3 border-t border-border-subtle">
      <Text className="flex-1 text-start text-sm text-muted-foreground">
        {label}
      </Text>
      <Text className="font-mono text-end text-sm font-semibold">{value}</Text>
    </View>
  );
}
