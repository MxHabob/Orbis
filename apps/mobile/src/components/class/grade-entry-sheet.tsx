/**
 * @module @orbis/mobile/components/class/grade-entry-sheet
 *
 * High-performance, component-focused Grade Entry Sheet for Mobile:
 * - Renders ONE active assessment component per row (eliminates 400+ simultaneous TextInputs)
 * - Passes primitive per-row props so typing only re-renders the active student row
 * - Supports Arabic/Persian digit normalization, Absent/Excused/Exempt quick toggles,
 *   inline validation, server-side infinite scroll, and hidden scroll indicators
 */

import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import type { GradeDto } from "@/lib/api/types";
import { useI18n } from "@/lib/i18n";
import { ExclamationCircle } from "@orbis/icons/native";
import type { StudentDto } from "@orbis/sdk";
import React, { memo, useCallback, useMemo, useRef } from "react";
import { FlatList, Pressable, TextInput, View } from "react-native";

export const GRADE_STATUS_ABSENT = "__ABSENT__";
export const GRADE_STATUS_EXCUSED = "__EXCUSED__";
export const GRADE_STATUS_EXEMPT = "__EXEMPT__";

export type GradeComponentColumn = {
  code: string;
  name: string;
  name_ar?: string | null;
  component_type?: string | null;
  max_score: number;
  sort_order: number;
};

export function normalizeNumericInput(raw: string): string {
  return raw
    .trim()
    .replace(/[٠-٩]/g, (d) => String(d.charCodeAt(0) - 0x660))
    .replace(/[۰-۹]/g, (d) => String(d.charCodeAt(0) - 0x6f0))
    .replace(/[٫,]/g, ".");
}

export function isStatusToken(val: string): boolean {
  return (
    val === GRADE_STATUS_ABSENT ||
    val === GRADE_STATUS_EXCUSED ||
    val === GRADE_STATUS_EXEMPT
  );
}

export function isValidDraftValue(raw: string, maxScore: number): boolean {
  const trimmed = raw.trim();
  if (!trimmed || isStatusToken(trimmed)) return true;
  const normalized = normalizeNumericInput(trimmed);
  if (!/^\d+(?:\.\d+)?$/.test(normalized)) return false;
  const num = Number(normalized);
  return Number.isFinite(num) && num >= 0 && num <= maxScore;
}

export function savedGradeToDraft(grade: GradeDto | undefined): string {
  if (!grade) return "";
  if (grade.is_absent) return GRADE_STATUS_ABSENT;
  if (grade.is_excused) return GRADE_STATUS_EXCUSED;
  if (grade.is_exempt) return GRADE_STATUS_EXEMPT;
  return String(Number(grade.score));
}

interface GradeStudentRowProps {
  studentId: string;
  studentName: string;
  studentNumber?: string | null;
  index: number;
  cellKey: string;
  value: string;
  isDirty: boolean;
  hasSaved: boolean;
  maxScore: number;
  onChangeCell: (cellKey: string, value: string) => void;
}

const GradeStudentRow = memo(function GradeStudentRow({
  studentName,
  studentNumber,
  index,
  cellKey,
  value,
  isDirty,
  hasSaved,
  maxScore,
  onChangeCell,
}: GradeStudentRowProps) {
  const theme = useTheme();
  const { t } = useI18n();
  const valid = isValidDraftValue(value, maxScore);

  const statusDisplay =
    value === GRADE_STATUS_ABSENT
      ? t("student_grade_absent")
      : value === GRADE_STATUS_EXCUSED
        ? t("student_grade_excused")
        : value === GRADE_STATUS_EXEMPT
          ? t("student_grade_exempt")
          : null;

  return (
    <View
      className="mb-2.5 flex-row items-center justify-between gap-2.5 rounded-md border bg-card px-3 py-2.5"
      style={{
        borderColor: !valid
          ? theme.destructive
          : isDirty
            ? theme.primary
            : theme.border,
      }}
    >
      {/* Student Index & Name */}
      <View className="min-w-0 flex-1 flex-row items-center gap-2.5">
        <View className="h-7 w-7 shrink-0 items-center justify-center rounded-sm bg-muted">
          <Text className="font-mono text-xs font-semibold text-muted-foreground">
            {index + 1}
          </Text>
        </View>
        <View className="min-w-0 flex-1">
          <Text
            className="text-start text-sm font-semibold text-foreground"
            numberOfLines={1}
          >
            {studentName}
          </Text>
          <Text
            className="text-start font-mono text-xs text-muted-foreground"
            numberOfLines={1}
          >
            {studentNumber || "—"}
            {hasSaved && !isDirty
              ? t("grades_saved_tag")
              : isDirty
                ? t("grades_edited_tag")
                : ""}
          </Text>
        </View>
      </View>

      {/* Quick Status Toggles (Absent / Excused / Exempt) */}
      <View className="flex-row items-center gap-1">
        {(
          [
            {
              token: GRADE_STATUS_ABSENT,
              short: t("grades_status_absent_short"),
              label: t("student_grade_absent"),
              color: theme.destructive,
            },
            {
              token: GRADE_STATUS_EXCUSED,
              short: t("grades_status_excused_short"),
              label: t("student_grade_excused"),
              color: theme.warning,
            },
            {
              token: GRADE_STATUS_EXEMPT,
              short: t("grades_status_exempt_short"),
              label: t("student_grade_exempt"),
              color: theme.mutedForeground,
            },
          ] as const
        ).map((st) => {
          const active = value === st.token;
          return (
            <Pressable
              key={st.token}
              accessibilityRole="button"
              accessibilityLabel={`${studentName} ${st.label}`}
              accessibilityState={{ selected: active }}
              onPress={() => onChangeCell(cellKey, active ? "" : st.token)}
              className="h-10 min-w-8 items-center justify-center rounded-sm border px-1.5"
              style={{
                backgroundColor: active ? `${st.color}20` : theme.card,
                borderColor: active ? st.color : theme.border,
              }}
            >
              <Text
                className="text-xs font-semibold"
                style={{
                  color: active ? st.color : theme.mutedForeground,
                }}
              >
                {st.short}
              </Text>
            </Pressable>
          );
        })}
      </View>

      {/* Single Score Input */}
      <View
        className="h-10 w-[72px] justify-center rounded-sm border px-2"
        style={{
          backgroundColor: statusDisplay ? theme.muted : theme.background,
          borderColor: !valid
            ? theme.destructive
            : isDirty
              ? theme.primary
              : theme.border,
        }}
      >
        {statusDisplay ? (
          <Pressable
            accessibilityRole="button"
            onPress={() => onChangeCell(cellKey, "")}
            className="h-full items-center justify-center"
          >
            <Text className="text-xs font-semibold text-foreground">
              {statusDisplay}
            </Text>
          </Pressable>
        ) : (
          <TextInput
            value={value}
            onChangeText={(text) => onChangeCell(cellKey, text)}
            keyboardType="decimal-pad"
            inputMode="decimal"
            maxLength={6}
            scrollEnabled={false}
            placeholder={`0-${maxScore}`}
            placeholderTextColor={theme.mutedForeground}
            className="p-0 text-center font-mono text-sm font-semibold text-foreground"
            accessibilityLabel={studentName}
          />
        )}
      </View>
    </View>
  );
});

interface GradeEntrySheetProps {
  roster: StudentDto[];
  activeComponent: GradeComponentColumn;
  existingGradesByStudent: Map<string, Map<string, GradeDto>>;
  drafts: Record<string, string>;
  periodId: string;
  subjectId: string;
  isArabic: boolean;
  onChangeCell: (cellKey: string, value: string) => void;
  onLoadMore?: () => void;
  isFetchingMore?: boolean;
  ListHeaderComponent?: React.ReactElement | undefined;
  ListEmptyComponent?: React.ReactElement | undefined;
}

export function GradeEntrySheet({
  roster,
  activeComponent,
  existingGradesByStudent,
  drafts,
  periodId,
  subjectId,
  isArabic,
  onChangeCell,
  onLoadMore,
  isFetchingMore = false,
  ListHeaderComponent,
  ListEmptyComponent,
}: GradeEntrySheetProps) {
  const theme = useTheme();
  const { t } = useI18n();
  const listRef = useRef<FlatList<StudentDto>>(null);

  const invalidIndices = useMemo(() => {
    const bad: number[] = [];
    roster.forEach((student, idx) => {
      const key = `${periodId}::${subjectId}::${student.id}::${activeComponent.code}`;
      if (Object.prototype.hasOwnProperty.call(drafts, key)) {
        if (!isValidDraftValue(drafts[key], activeComponent.max_score)) {
          bad.push(idx);
        }
      }
    });
    return bad;
  }, [
    activeComponent.code,
    activeComponent.max_score,
    drafts,
    periodId,
    roster,
    subjectId,
  ]);

  const dirtyCount = useMemo(() => Object.keys(drafts).length, [drafts]);

  const jumpToInvalid = useCallback(() => {
    if (invalidIndices.length === 0) return;
    listRef.current?.scrollToIndex({
      index: invalidIndices[0],
      animated: true,
      viewPosition: 0.2,
    });
  }, [invalidIndices]);

  const keyExtractor = useCallback((item: StudentDto) => String(item.id), []);

  const renderItem = useCallback(
    ({ item, index }: { item: StudentDto; index: number }) => {
      const sid = String(item.id);
      const cellKey = `${periodId}::${subjectId}::${sid}::${activeComponent.code}`;
      const existing = existingGradesByStudent
        .get(sid)
        ?.get(activeComponent.code);
      const savedVal = savedGradeToDraft(existing);
      const hasDraft = Object.prototype.hasOwnProperty.call(drafts, cellKey);
      const value = hasDraft ? drafts[cellKey] : savedVal;
      const isDirty = hasDraft && value !== savedVal;
      const studentName = isArabic
        ? item.name_ar || item.full_name
        : item.display_name || item.full_name;

      return (
        <GradeStudentRow
          studentId={sid}
          studentName={studentName}
          studentNumber={item.student_number}
          index={index}
          cellKey={cellKey}
          value={value}
          isDirty={isDirty}
          hasSaved={Boolean(existing)}
          maxScore={activeComponent.max_score}
          onChangeCell={onChangeCell}
        />
      );
    },
    [
      activeComponent.code,
      activeComponent.max_score,
      drafts,
      existingGradesByStudent,
      isArabic,
      onChangeCell,
      periodId,
      subjectId,
    ],
  );

  const summaryBar = (
    <View className="mb-2.5 flex-row flex-wrap items-center justify-between gap-2 rounded-md border border-border bg-card px-3 py-2">
      <Text className="text-xs font-medium text-muted-foreground">
        {t("grades_summary_bar", { total: roster.length, edited: dirtyCount })}
      </Text>
      {invalidIndices.length > 0 ? (
        <Pressable
          accessibilityRole="button"
          onPress={jumpToInvalid}
          className="flex-row items-center gap-1 rounded-sm px-2 py-1"
          style={{ backgroundColor: `${theme.destructive}1A` }}
        >
          <ExclamationCircle size={13} color={theme.destructive} />
          <Text
            className="text-xs font-semibold"
            style={{ color: theme.destructive }}
          >
            {t("grades_invalid_jump", { count: invalidIndices.length })}
          </Text>
        </Pressable>
      ) : null}
    </View>
  );

  return (
    <FlatList
      ref={listRef}
      data={roster}
      keyExtractor={keyExtractor}
      renderItem={renderItem}
      showsVerticalScrollIndicator={false}
      keyboardShouldPersistTaps="handled"
      initialNumToRender={10}
      maxToRenderPerBatch={8}
      windowSize={5}
      removeClippedSubviews
      onEndReached={onLoadMore}
      onEndReachedThreshold={0.4}
      onScrollToIndexFailed={() => {
        listRef.current?.scrollToOffset({ offset: 0, animated: true });
      }}
      ListHeaderComponent={
        <View>
          {ListHeaderComponent}
          {roster.length > 0 ? summaryBar : null}
        </View>
      }
      ListEmptyComponent={ListEmptyComponent}
      ListFooterComponent={
        isFetchingMore ? (
          <View className="items-center py-3">
            <LoadingIndicator size="sm" />
          </View>
        ) : undefined
      }
      contentContainerStyle={{ paddingBottom: 32 }}
    />
  );
}
