import { Banknotes, CreditCard } from "@orbis/icons/native";
import { useFocusEffect, useLocalSearchParams } from "expo-router";
import { useCallback, useState } from "react";
import { Pressable, View } from "react-native";
import { StudentRecordLayout } from "@/components/student-record-layout";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Drawer,
  DrawerContent,
  DrawerHeader,
  DrawerScrollView,
  DrawerTitle,
} from "@/components/ui/drawer";
import { EmptyState } from "@/components/ui/empty-state";
import { Text } from "@/components/ui/text";
import {
  useFeesQuery,
  useFeeTotalsQuery,
  useLinkedStudentId,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import type { StudentFeeDto } from "@/lib/api/types";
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

export default function StudentFeesScreen() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const theme = useTheme();
  const { t, formatDate, formatCurrency, formatNumber } = useI18n();
  const { studentId, isLinked, isResolving, identityMissing, retryIdentity } =
    useLinkedStudentId(typeof id === "string" ? id : undefined);
  const query = useFeesQuery(studentId);
  const totals = useFeeTotalsQuery(studentId);
  const [selectedId, setSelectedId] = useState<string>();
  const [detailOpen, setDetailOpen] = useState(false);
  const fees = query.data?.pages.flatMap((page) => page.items) ?? [];
  const selected = fees.find((fee) => fee.id === selectedId);
  const statusLabel = (fee: StudentFeeDto) =>
    t(STATUS_LABELS[fee.status.toLowerCase()] ?? "student_fee_pending");

  const refetchFees = query.refetch;
  const refetchTotals = totals.refetch;
  useFocusEffect(
    useCallback(() => {
      if (!studentId) return;
      void refetchFees({ cancelRefetch: false });
      void refetchTotals({ cancelRefetch: false });
    }, [studentId, refetchFees, refetchTotals]),
  );

  const currency =
    totals.data?.length === 1 ? totals.data[0].currency : undefined;
  const amount = (value: number | string) =>
    currency
      ? formatCurrency(Number(value), currency)
      : formatNumber(Number(value));

  function refresh() {
    void refetchFees();
    void refetchTotals();
  }

  return (
    <StudentRecordLayout
      title={t("student_fees")}
      isPending={isResolving || (isLinked && query.isPending)}
      isError={!isResolving && (!isLinked || query.isError)}
      errorTitle={identityMissing ? t("student_profile_missing") : undefined}
      errorDescription={
        isLinked || isResolving || identityMissing
          ? undefined
          : t("student_access_denied")
      }
      canRetry={isLinked || identityMissing}
      refreshing={query.isRefetching || totals.isRefetching}
      onRefresh={isLinked ? refresh : undefined}
      onRetry={() => {
        if (isLinked) refresh();
        else void retryIdentity();
      }}
    >
      {totals.data?.length ? (
        <View className="gap-two rounded-2xl border border-border-subtle bg-card px-five py-four">
          <View className="flex-row items-center gap-two">
            <CreditCard size={20} color={theme.primary} />
            <Text className="flex-1 text-start text-sm font-medium text-muted-foreground">
              {t("student_total_balance_due")}
            </Text>
          </View>
          {totals.data.map((total) => (
            <Text
              key={total.currency}
              className="text-start text-3xl font-bold"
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
        <View className="overflow-hidden rounded-2xl border border-border-subtle bg-card">
          {fees.map((fee, index) => (
            <Pressable
              key={fee.id}
              accessibilityRole="button"
              accessibilityLabel={`${t("student_invoice_details")}, ${amount(fee.balance_due)}, ${statusLabel(fee)}`}
              onPress={() => {
                setSelectedId(fee.id);
                setDetailOpen(true);
              }}
              className={`min-h-16 flex-row items-center gap-three px-four py-three active:bg-muted ${index > 0 ? "border-t border-border-subtle" : ""}`}
            >
              <View className="min-w-0 flex-1 gap-one">
                <Text className="text-start text-sm font-semibold">
                  {t("student_fee")}
                </Text>
                <Text className="text-start text-xs text-muted-foreground">
                  {formatDate(fee.due_date)}
                </Text>
              </View>
              <View className="items-end gap-one">
                <Text className="text-end text-sm font-bold">
                  {amount(fee.balance_due)}
                </Text>
                <Badge
                  variant={
                    fee.status.toLowerCase() === "overdue"
                      ? "destructive"
                      : "secondary"
                  }
                >
                  <Text className="text-xs">{statusLabel(fee)}</Text>
                </Badge>
              </View>
            </Pressable>
          ))}
        </View>
      )}
      {query.hasNextPage ? (
        <Button
          variant="outline"
          title={t("student_fees_load_more")}
          loading={query.isFetchingNextPage}
          onPress={() => void query.fetchNextPage()}
        />
      ) : null}

      <Drawer
        visible={detailOpen && Boolean(selected)}
        onClose={() => setDetailOpen(false)}
      >
        <DrawerContent>
          {selected ? (
            <>
              <DrawerHeader>
                <DrawerTitle>{t("student_invoice_details")}</DrawerTitle>
              </DrawerHeader>
              <DrawerScrollView contentContainerClassName="gap-three px-five pb-five">
                <View className="items-start gap-one pb-three">
                  <Text className="text-sm text-muted-foreground">
                    {t("student_fee_balance")}
                  </Text>
                  <Text className="text-3xl font-bold">
                    {amount(selected.balance_due)}
                  </Text>
                  <Badge variant="secondary">
                    <Text className="text-xs">{statusLabel(selected)}</Text>
                  </Badge>
                </View>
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
              </DrawerScrollView>
            </>
          ) : null}
        </DrawerContent>
      </Drawer>
    </StudentRecordLayout>
  );
}

function InvoiceLine({ label, value }: { label: string; value: string }) {
  return (
    <View className="min-h-10 flex-row items-center justify-between gap-three border-t border-border-subtle">
      <Text className="flex-1 text-start text-sm text-muted-foreground">
        {label}
      </Text>
      <Text className="text-end text-sm font-semibold">{value}</Text>
    </View>
  );
}
