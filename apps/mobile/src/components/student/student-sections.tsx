/**
 * @module @orbis/mobile/components/student/student-sections
 *
 * Clean, uncluttered Desktop-aligned sections for Student Dashboard:
 * - StudentRecentEvents: Upcoming exams and approaching/overdue fee due dates
 * - StudentStatementSection: Account statement showing first 5 items + "Show More"
 * - StudentGradesSection: Subject-grouped grades matrix matching Desktop StudentGrades
 *   (Rows = Subjects with totals, Components = localized assessments, first 5 + Show More)
 */

import { ChevronLeft, ChevronRight } from "@orbis/icons/native";
import React, { memo, useMemo, useState } from "react";
import { Pressable, View, useWindowDimensions } from "react-native";
import { Badge, type BadgeVariant } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Text } from "@/components/ui/text";
import type {
  MobileStudentFeeItem,
  StudentExamItem,
  StudentGradesMatrixData,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import type { GradeDto } from "@/lib/api/types";
import { useI18n } from "@/lib/i18n";
import type { TranslationKey } from "@/lib/i18n/types";

const PAGE_STEP = 5;

const FEE_STATUS_LABELS: Record<string, TranslationKey> = {
  pending: "student_fee_pending",
  partially_paid: "student_fee_partially_paid",
  paid: "student_fee_paid",
  overdue: "student_fee_overdue",
  cancelled: "student_fee_cancelled",
  refunded: "student_fee_refunded",
};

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

export interface StudentRecentEventsProps {
  exams: readonly StudentExamItem[];
  fees: readonly MobileStudentFeeItem[];
}

export const StudentRecentEvents = memo(function StudentRecentEvents({
  exams,
  fees,
}: StudentRecentEventsProps) {
  const theme = useTheme();
  const { t, isArabic, formatDate } = useI18n();

  const now = Date.now();
  const fourteenDaysMs = 14 * 24 * 60 * 60 * 1000;

  const upcomingExams = exams
    .filter(({ schedule }) => {
      if (!schedule?.exam_date) return false;
      const ts = new Date(schedule.exam_date).getTime();
      return Number.isFinite(ts) && ts >= now - 24 * 60 * 60 * 1000;
    })
    .slice(0, 3);

  const dueSoonFees = fees
    .filter((fee) => {
      const st = fee.status.toLowerCase();
      if (st === "paid" || st === "cancelled" || st === "refunded") {
        return false;
      }
      if (st === "overdue") return true;
      if (!fee.due_date) return false;
      const ts = new Date(fee.due_date).getTime();
      return Number.isFinite(ts) && ts - now <= fourteenDaysMs;
    })
    .slice(0, 2);

  if (upcomingExams.length === 0 && dueSoonFees.length === 0) {
    return null;
  }

  return (
    <View className="gap-2">
      <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
        {t("student_recent_events")}
      </Text>
      <View className="overflow-hidden rounded-md border border-border bg-card">
        {dueSoonFees.map((fee, idx) => {
          const isOverdue = fee.status.toLowerCase() === "overdue";
          return (
            <View
              key={`due-${fee.id}`}
              className={`flex-row items-center justify-between gap-3 px-4 py-3 ${
                idx > 0 ? "border-t border-border/50" : ""
              }`}
            >
              <View className="flex-1 flex-row items-center gap-2.5">
                <View
                  className="h-2 w-2 rounded-full"
                  style={{
                    backgroundColor: isOverdue
                      ? theme.destructive
                      : theme.warning,
                  }}
                />
                <Text
                  numberOfLines={1}
                  className="flex-1 text-start text-sm font-medium text-foreground"
                >
                  {isOverdue
                    ? t("student_overdue_payment")
                    : t("student_upcoming_payment")}
                </Text>
              </View>
              <Text className="text-xs font-medium text-muted-foreground">
                {formatDate(fee.due_date)}
              </Text>
            </View>
          );
        })}

        {upcomingExams.map(({ schedule, session, subject }, idx) => {
          const title =
            (isArabic ? subject?.name_ar : subject?.name) ||
            subject?.name ||
            (isArabic ? session?.name_ar : session?.name) ||
            session?.name ||
            t("student_exams");
          const showBorder = idx > 0 || dueSoonFees.length > 0;
          return (
            <View
              key={`exam-${schedule.id}`}
              className={`flex-row items-center justify-between gap-3 px-4 py-3 ${
                showBorder ? "border-t border-border/50" : ""
              }`}
            >
              <View className="flex-1 flex-row items-center gap-2.5">
                <View
                  className="h-2 w-2 rounded-full"
                  style={{ backgroundColor: subject?.color || theme.primary }}
                />
                <Text
                  numberOfLines={1}
                  className="flex-1 text-start text-sm font-medium text-foreground"
                >
                  {t("student_exam_prefix", { title })}
                </Text>
              </View>
              <Text className="text-xs font-medium text-muted-foreground">
                {schedule.exam_date ? formatDate(schedule.exam_date) : ""}
              </Text>
            </View>
          );
        })}
      </View>
    </View>
  );
});

export interface StudentStatementSectionProps {
  fees: readonly MobileStudentFeeItem[];
  totals?: readonly { currency: string; balance: string | number }[];
  onViewAll?: () => void;
}

export const StudentStatementSection = memo(function StudentStatementSection({
  fees,
  totals,
  onViewAll,
}: StudentStatementSectionProps) {
  const theme = useTheme();
  const { t, l, isArabic, formatDate, formatCurrency, formatNumber } =
    useI18n();
  const [visibleCount, setVisibleCount] = useState(PAGE_STEP);
  const DirectionChevron = isArabic ? ChevronLeft : ChevronRight;

  const currency = totals?.length === 1 ? totals[0].currency : undefined;
  const formatAmount = (value: number | string) =>
    currency
      ? formatCurrency(Number(value), currency)
      : formatNumber(Number(value));

  const visibleFees = fees.slice(0, visibleCount);
  const hasMore = fees.length > visibleCount;

  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between gap-2">
        <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          {t("student_statement_title")}
        </Text>
        {totals && totals.length > 0 ? (
          <Text className="text-xs font-bold text-foreground">
            {t("student_statement_balance", {
              balance: totals
                .map((tot) =>
                  tot.currency
                    ? formatCurrency(Number(tot.balance), tot.currency)
                    : formatNumber(Number(tot.balance)),
                )
                .join(" · "),
            })}
          </Text>
        ) : null}
      </View>

      {fees.length === 0 ? (
        <View className="rounded-md border border-border bg-card px-4 py-4">
          <Text className="text-center text-sm text-muted-foreground">
            {t("student_statement_empty")}
          </Text>
        </View>
      ) : (
        <View className="overflow-hidden rounded-md border border-border bg-card">
          {visibleFees.map((fee, idx) => {
            const label = t(
              FEE_STATUS_LABELS[fee.status.toLowerCase()] ??
                "student_fee_pending",
            );
            return (
              <View
                key={fee.id}
                className={`flex-row items-center justify-between gap-3 px-4 py-3 ${
                  idx > 0 ? "border-t border-border/50" : ""
                }`}
              >
                <View className="min-w-0 flex-1 gap-0.5">
                  <Text
                    numberOfLines={1}
                    className="text-start text-sm font-medium text-foreground"
                  >
                    {l(fee.fee_template_name_ar, fee.fee_template_name) ||
                      fee.fee_category ||
                      t("student_statement_entry")}
                  </Text>
                  <Text className="text-start text-xs text-muted-foreground">
                    {formatDate(fee.due_date)}
                  </Text>
                </View>

                <View className="items-end gap-1">
                  <Text className="font-mono text-sm font-semibold text-foreground">
                    {formatAmount(fee.balance_due)}
                  </Text>
                  <Badge variant={feeStatusVariant(fee.status)} size="sm">
                    {label}
                  </Badge>
                </View>
              </View>
            );
          })}

          {hasMore ? (
            <View className="border-t border-border/50 px-4 py-1.5">
              <Button
                title={t("student_show_more")}
                variant="ghost"
                size="sm"
                onPress={() => setVisibleCount((prev) => prev + PAGE_STEP)}
                fullWidth
              />
            </View>
          ) : null}

          {onViewAll ? (
            <Pressable
              accessibilityRole="button"
              onPress={onViewAll}
              className="min-h-11 flex-row items-center justify-between border-t border-border/50 px-4 py-2.5 active:bg-muted"
            >
              <Text className="text-sm font-semibold text-primary">
                {t("student_view_full_statement")}
              </Text>
              <DirectionChevron size={16} color={theme.primary} />
            </Pressable>
          ) : null}
        </View>
      )}
    </View>
  );
});

export interface StudentGradesSectionProps {
  data?: StudentGradesMatrixData;
  filterPeriodId?: string | null;
  showAllSubjects?: boolean;
  onViewAll?: () => void;
}

type SubjectGradeRow = {
  sectionSubjectId: string;
  subjectName: string;
  subjectColor?: string | null;
  totalScore: number;
  totalMax: number;
  percentage: number | null;
  items: {
    id: string;
    label: string;
    scoreText: string;
    sortOrder: number;
  }[];
};

export const StudentGradesSection = memo(function StudentGradesSection({
  data,
  filterPeriodId,
  showAllSubjects = false,
  onViewAll,
}: StudentGradesSectionProps) {
  const theme = useTheme();
  const { t, isArabic, formatNumber } = useI18n();
  const { width } = useWindowDimensions();
  const [visibleCount, setVisibleCount] = useState(PAGE_STEP);
  const DirectionChevron = isArabic ? ChevronLeft : ChevronRight;

  const compBasis = width >= 600 ? "31%" : width >= 350 ? "48%" : "100%";

  const { subjectRows, overallAverage } = useMemo(() => {
    const allGrades = data?.grades ?? [];
    const grades = filterPeriodId
      ? allGrades.filter((g) => g.period_id === filterPeriodId)
      : allGrades;
    const sectionSubjects = data?.sectionSubjects ?? [];
    const subjects = data?.subjects ?? [];
    const schemes = data?.schemes ?? [];

    const sectionSubjectById = new Map(
      sectionSubjects.map((ss) => [ss.id, ss]),
    );
    const subjectById = new Map(subjects.map((s) => [s.id, s]));
    const schemeById = new Map(schemes.map((sc) => [sc.id, sc]));
    const defaultScheme = schemes.find((sc) => sc.is_default) ?? schemes[0];

    // Group grades by section_subject_id (matching Desktop StudentGrades)
    const grouped = new Map<string, GradeDto[]>();
    for (const g of grades) {
      const key = g.section_subject_id;
      const list = grouped.get(key) ?? [];
      list.push(g);
      grouped.set(key, list);
    }

    const rows: SubjectGradeRow[] = [];
    let grandTotal = 0;
    let grandMax = 0;

    for (const [sectionSubjectId, subjectGrades] of grouped.entries()) {
      const ss = sectionSubjectById.get(sectionSubjectId);
      const subject = ss ? subjectById.get(ss.subject_id) : undefined;
      const scheme = ss?.scheme_id
        ? (schemeById.get(ss.scheme_id) ?? defaultScheme)
        : defaultScheme;

      const compMetaByCode = new Map(
        (scheme?.components ?? []).map((c) => [c.code, c]),
      );

      const subjectName = subject
        ? isArabic
          ? subject.name_ar || subject.name
          : subject.name
        : t("student_grade_subject_fallback");

      let totalScore = 0;
      let totalMax = 0;
      let hasNumeric = false;

      const items = subjectGrades.map((g) => {
        const code = g.component_code || g.component_id || "";
        const compMeta = compMetaByCode.get(code);
        const label = compMeta
          ? (isArabic ? compMeta.nameAr || compMeta.name : compMeta.name) ||
            code
          : code || t("student_grade_assessment_fallback");

        const s = Number(g.score);
        const m = Number(g.max_score);
        let scoreText: string;
        if (g.is_absent) {
          scoreText = t("student_grade_absent");
        } else if (g.is_excused) {
          scoreText = t("student_grade_excused");
        } else if (g.is_exempt) {
          scoreText = t("student_grade_exempt");
        } else if (Number.isFinite(s) && Number.isFinite(m)) {
          scoreText = `${formatNumber(s)}/${formatNumber(m)}`;
          totalScore += s;
          totalMax += m;
          hasNumeric = true;
        } else {
          scoreText = String(g.score);
        }

        return {
          id: g.id,
          label,
          scoreText,
          sortOrder: compMeta?.sortOrder ?? 999,
        };
      });

      items.sort(
        (a, b) =>
          a.sortOrder - b.sortOrder ||
          a.label.localeCompare(b.label, isArabic ? "ar" : "en"),
      );

      if (hasNumeric && totalMax > 0) {
        grandTotal += totalScore;
        grandMax += totalMax;
      }

      rows.push({
        sectionSubjectId,
        subjectName,
        subjectColor: subject?.color,
        totalScore,
        totalMax,
        percentage:
          hasNumeric && totalMax > 0
            ? Math.round((totalScore / totalMax) * 100)
            : null,
        items,
      });
    }

    rows.sort((a, b) =>
      a.subjectName.localeCompare(b.subjectName, isArabic ? "ar" : "en"),
    );

    const avg = grandMax > 0 ? Math.round((grandTotal / grandMax) * 100) : null;

    return { subjectRows: rows, overallAverage: avg };
  }, [data, filterPeriodId, formatNumber, isArabic, t]);

  const visibleSubjects = showAllSubjects
    ? subjectRows
    : subjectRows.slice(0, visibleCount);
  const hasMore = !showAllSubjects && subjectRows.length > visibleCount;

  return (
    <View className="gap-2">
      <View className="flex-row items-center justify-between gap-2">
        <Text className="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
          {t("student_grades")}
        </Text>
        {overallAverage !== null ? (
          <Text className="text-xs font-bold text-primary">
            {t("student_average_label", { avg: formatNumber(overallAverage) })}
          </Text>
        ) : null}
      </View>

      {subjectRows.length === 0 ? (
        <View className="rounded-md border border-border bg-card px-4 py-4">
          <Text className="text-center text-sm text-muted-foreground">
            {t("student_no_grades")}
          </Text>
        </View>
      ) : (
        <View className="overflow-hidden rounded-md border border-border bg-card">
          {visibleSubjects.map((row, idx) => (
            <View
              key={row.sectionSubjectId}
              className={`gap-2 px-4 py-3 ${
                idx > 0 ? "border-t border-border/50" : ""
              }`}
            >
              {/* Subject Header Row + Subject Total */}
              <View className="flex-row items-center justify-between gap-3">
                <View className="flex-1 flex-row items-center gap-2">
                  <View
                    className="h-2.5 w-2.5 rounded-full"
                    style={{
                      backgroundColor: row.subjectColor || theme.primary,
                    }}
                  />
                  <Text
                    numberOfLines={1}
                    className="flex-1 text-start text-sm font-bold text-foreground"
                  >
                    {row.subjectName}
                  </Text>
                </View>

                <Text className="font-mono text-sm font-bold text-primary">
                  {row.totalMax > 0
                    ? `${formatNumber(row.totalScore)}/${formatNumber(row.totalMax)}${
                        row.percentage !== null
                          ? ` (${formatNumber(row.percentage)}%)`
                          : ""
                      }`
                    : "—"}
                </Text>
              </View>

              {/* Responsive ERP Assessment Components Grid */}
              <View className="flex-row flex-wrap gap-2">
                {row.items.map((comp) => (
                  <View
                    key={comp.id}
                    className="flex-row items-center justify-between gap-2 rounded-sm bg-muted/40 px-2.5 py-1.5"
                    style={{ flexBasis: compBasis, flexGrow: 1 }}
                  >
                    <Text
                      numberOfLines={1}
                      className="flex-1 text-start text-xs text-muted-foreground"
                    >
                      {comp.label}
                    </Text>
                    <Text className="font-mono text-xs font-semibold text-foreground">
                      {comp.scoreText}
                    </Text>
                  </View>
                ))}
              </View>
            </View>
          ))}

          {hasMore ? (
            <View className="border-t border-border/50 px-4 py-1.5">
              <Button
                title={t("student_show_more")}
                variant="ghost"
                size="sm"
                onPress={() => setVisibleCount((prev) => prev + PAGE_STEP)}
                fullWidth
              />
            </View>
          ) : null}

          {onViewAll ? (
            <Pressable
              accessibilityRole="button"
              onPress={onViewAll}
              className="min-h-11 flex-row items-center justify-between border-t border-border/50 px-4 py-2.5 active:bg-muted"
            >
              <Text className="text-sm font-semibold text-primary">
                {t("student_view_all_grades")}
              </Text>
              <DirectionChevron size={16} color={theme.primary} />
            </Pressable>
          ) : null}
        </View>
      )}
    </View>
  );
});
