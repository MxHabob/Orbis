import { FLOATING_HEADER_OFFSET, Header } from "@/components/header";
import { Card } from "@/components/ui/card";
import { DateNavigator } from "@/components/ui/date-navigator";
import { DateTimePickerDrawer } from "@/components/ui/date-time-picker";
import { EmptyState } from "@/components/ui/empty-state";
import { ErrorState } from "@/components/ui/error-state";
import { SkeletonAttendanceScreen } from "@/components/ui/skeleton";
import { Text } from "@/components/ui/text";
import { useToast } from "@/components/ui/toast";
import {
  type StudentScheduleItem,
  type TeacherRosterEntry,
  useBatchMarkAttendanceMutation,
  useClassAttendanceQuery,
  useClassScheduleQuery,
  useCurrentOrgQuery,
  useTeacherClassDataQuery,
} from "@/hooks/use-api-queries";
import { useTheme } from "@/hooks/use-theme";
import type { AttendanceDto } from "@/lib/api/types";
import { useI18n } from "@/lib/i18n";
import { formatDateKey } from "@/lib/i18n/format";
import type { TranslationKey } from "@/lib/i18n/types";
import { LoadingIndicator } from "@/components/ui/loading-indicator";
import { useEffectiveContext } from "@/providers/effective-context";
import { Check, Search, XMark } from "@orbis/icons/native";
import { useLocalSearchParams, useRouter } from "expo-router";
import { memo, useCallback, useMemo, useState } from "react";
import {
  FlatList,
  Pressable,
  RefreshControl,
  TextInput,
  View,
} from "react-native";
import { useSafeAreaInsets } from "react-native-safe-area-context";

const attendanceOptions: {
  value: string;
  key: TranslationKey;
  activeContainerClass: string;
  activeTextClass: string;
}[] = [
  {
    value: "present",
    key: "student_attendance_present",
    activeContainerClass: "border-success bg-success/10",
    activeTextClass: "text-success",
  },
  {
    value: "absent",
    key: "student_attendance_absent",
    activeContainerClass: "border-destructive bg-destructive/10",
    activeTextClass: "text-destructive",
  },
  {
    value: "late",
    key: "student_attendance_late",
    activeContainerClass: "border-warning bg-warning/10",
    activeTextClass: "text-warning",
  },
  {
    value: "excused",
    key: "student_attendance_excused",
    activeContainerClass: "border-primary bg-primary/10",
    activeTextClass: "text-primary",
  },
];

function isValidDate(value: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false;
  const date = new Date(`${value}T00:00:00Z`);
  return (
    !Number.isNaN(date.getTime()) && date.toISOString().slice(0, 10) === value
  );
}

function shiftDate(value: string, amount: number) {
  const date = new Date(`${value}T00:00:00Z`);
  date.setUTCDate(date.getUTCDate() + amount);
  return date.toISOString().slice(0, 10);
}

interface AttendanceStudentRowProps {
  entry: TeacherRosterEntry;
  selectedStatus?: string;
  isAlreadyRecorded: boolean;
  isArabic: boolean;
  onSelectStatus: (studentId: string, status: string) => void;
}

const AttendanceStudentRow = memo(function AttendanceStudentRow({
  entry,
  selectedStatus,
  isAlreadyRecorded,
  isArabic,
  onSelectStatus,
}: AttendanceStudentRowProps) {
  const { t } = useI18n();
  const { student, enrollment } = entry;
  const studentName = isArabic
    ? student.name_ar || student.full_name
    : student.display_name || student.full_name;

  return (
    <Card variant="outline" padding="three" className="mb-2.5">
      <View className="gap-2.5">
        <View className="flex-row items-center justify-between gap-two">
          <View className="min-w-0 flex-1 flex-row items-center gap-2">
            <Text
              numberOfLines={1}
              className="shrink text-start text-sm font-semibold text-foreground"
            >
              {studentName}
            </Text>
            {isAlreadyRecorded ? (
              <View className="rounded-full bg-success/12 px-2 py-0.5">
                <Text className="text-xs font-semibold text-success">
                  {t("teacher_already_recorded")}
                </Text>
              </View>
            ) : null}
          </View>
          {enrollment.student_number ? (
            <Text className="font-mono text-xs text-muted-foreground">
              {enrollment.student_number}
            </Text>
          ) : null}
        </View>

        <View className="flex-row gap-1.5">
          {attendanceOptions.map((option) => {
            const isSelected = selectedStatus === option.value;
            return (
              <Pressable
                key={option.value}
                accessibilityRole="button"
                accessibilityState={{ selected: isSelected }}
                onPress={() => onSelectStatus(student.id, option.value)}
                className={`min-h-10 flex-1 items-center justify-center rounded-md border px-2 py-2 active:opacity-80 ${
                  isSelected
                    ? option.activeContainerClass
                    : "border-border bg-background"
                }`}
              >
                <Text
                  numberOfLines={1}
                  className={`text-xs font-semibold ${
                    isSelected ? option.activeTextClass : "text-foreground"
                  }`}
                >
                  {t(option.key)}
                </Text>
              </Pressable>
            );
          })}
        </View>
      </View>
    </Card>
  );
});

export default function ClassAttendanceScreen() {
  const {
    id,
    lessonId,
    date: requestedDate,
  } = useLocalSearchParams<{
    id: string;
    lessonId?: string;
    date?: string;
  }>();
  const router = useRouter();
  const insets = useSafeAreaInsets();
  const theme = useTheme();
  const classId = typeof id === "string" ? id : undefined;
  const organizationQuery = useCurrentOrgQuery();
  const timeZone = organizationQuery.data?.timezone;
  const today = timeZone ? formatDateKey(new Date(), timeZone) : undefined;
  const [dateOverride, setDate] = useState<string>();
  const [datePickerOpen, setDatePickerOpen] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");

  const date =
    dateOverride ??
    (typeof requestedDate === "string" && isValidDate(requestedDate)
      ? requestedDate
      : today);
  const [selectedLessonId, setSelectedLessonId] = useState(
    typeof lessonId === "string" ? lessonId : "",
  );
  const [selectedStatuses, setSelectedStatuses] = useState<
    Record<string, string>
  >({});

  const classQuery = useTeacherClassDataQuery(classId);
  const scheduleQuery = useClassScheduleQuery(classId);
  const attendanceQuery = useClassAttendanceQuery(
    classId,
    date,
    classQuery.isInScope,
  );
  const mutation = useBatchMarkAttendanceMutation();
  const { hasPermission } = useEffectiveContext();
  const { t, isArabic, formatDate } = useI18n();
  const toast = useToast();
  const canRecord = hasPermission("attendance:write");

  const weekday = new Date(`${date}T00:00:00Z`).getUTCDay() + 1;
  const lessonsToday = useMemo(
    () =>
      (scheduleQuery.data ?? []).filter(
        (item: StudentScheduleItem) =>
          item.timeSlot.day_of_week === weekday && !item.timeSlot.is_break,
      ),
    [scheduleQuery.data, weekday],
  );
  const selectedLesson =
    lessonsToday.find(({ lesson }) => lesson.id === selectedLessonId) ??
    (lessonsToday.length === 1 ? lessonsToday[0] : undefined);
  const activeLessonId = selectedLesson?.lesson.id;

  const recordedByStudent = useMemo(
    () =>
      new Map(
        (attendanceQuery.data ?? [])
          .filter(
            (record: AttendanceDto) =>
              record.scheduled_lesson_id === activeLessonId &&
              record.section_subject_id ===
                selectedLesson?.lesson.section_subject_id,
          )
          .map((record: AttendanceDto) => [record.student_id, record]),
      ),
    [activeLessonId, attendanceQuery.data, selectedLesson],
  );

  const roster = useMemo(
    () => classQuery.data?.roster ?? [],
    [classQuery.data?.roster],
  );

  const filteredRoster = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return roster;
    return roster.filter(({ student, enrollment }) => {
      const name = (
        student.name_ar ||
        student.display_name ||
        student.full_name ||
        ""
      ).toLowerCase();
      const num = (enrollment.student_number || "").toLowerCase();
      return (
        name.includes(q) ||
        (student.full_name || "").toLowerCase().includes(q) ||
        num.includes(q)
      );
    });
  }, [roster, searchQuery]);

  const markedCount = roster.filter(({ student }: TeacherRosterEntry) => {
    const status = selectedStatuses[student.id];
    const existingStatus = recordedByStudent
      .get(student.id)
      ?.status.toLowerCase();
    return status && status !== existingStatus;
  }).length;

  const isError =
    !classQuery.isInScope ||
    organizationQuery.isError ||
    (!organizationQuery.isPending && !date) ||
    classQuery.isError ||
    scheduleQuery.isError ||
    attendanceQuery.isError;
  const isPending =
    !isError &&
    (organizationQuery.isPending ||
      classQuery.isPending ||
      scheduleQuery.isPending ||
      attendanceQuery.isPending);

  const handleSelectStatus = useCallback(
    (studentId: string, status: string) => {
      setSelectedStatuses((current) => ({
        ...current,
        [studentId]: status,
      }));
    },
    [],
  );

  const markAllPresent = useCallback(() => {
    setSelectedStatuses((current) => {
      const next = { ...current };
      for (const { student } of filteredRoster) {
        if (!next[student.id] && !recordedByStudent.has(student.id)) {
          next[student.id] = "present";
        }
      }
      return next;
    });
  }, [filteredRoster, recordedByStudent]);

  const saveAttendance = async () => {
    if (!classId || !date || !canRecord || !selectedLesson) return;
    const items = roster.flatMap(({ student }: TeacherRosterEntry) => {
      const status = selectedStatuses[student.id];
      const existingStatus = recordedByStudent
        .get(student.id)
        ?.status.toLowerCase();
      if (!status || status === existingStatus) return [];
      return [
        {
          student_id: student.id,
          status,
          section_subject_id: selectedLesson.lesson.section_subject_id,
          scheduled_lesson_id: selectedLesson.lesson.id,
        },
      ];
    });
    if (items.length === 0) return;
    try {
      await mutation.mutateAsync({ section_id: classId, date, items });
      setSelectedStatuses({});
      await attendanceQuery.refetch();
      toast.success(t("teacher_save_success"));
    } catch (error) {
      toast.error(error instanceof Error ? error.message : t("common_error"));
    }
  };

  const refreshAll = useCallback(() => {
    void classQuery.refetch();
    void scheduleQuery.refetch();
    if (date) void attendanceQuery.refetch();
    if (!organizationQuery.data || organizationQuery.isError) {
      void organizationQuery.refetch();
    }
  }, [attendanceQuery, classQuery, date, organizationQuery, scheduleQuery]);

  const keyExtractor = useCallback(
    (item: TeacherRosterEntry) => String(item.student.id),
    [],
  );

  const renderItem = useCallback(
    ({ item }: { item: TeacherRosterEntry }) => {
      const record = recordedByStudent.get(item.student.id);
      const selectedStatus =
        selectedStatuses[item.student.id] ?? record?.status.toLowerCase();
      return (
        <AttendanceStudentRow
          entry={item}
          selectedStatus={selectedStatus}
          isAlreadyRecorded={Boolean(record)}
          isArabic={isArabic}
          onSelectStatus={handleSelectStatus}
        />
      );
    },
    [handleSelectStatus, isArabic, recordedByStudent, selectedStatuses],
  );

  const showFloatingActionBar =
    canRecord &&
    Boolean(selectedLesson) &&
    roster.length > 0 &&
    !isPending &&
    !isError;

  const listHeader = useMemo(
    () => (
      <View className="mb-three gap-three">
        <DateNavigator
          dateLabel={formatDate(date)}
          isToday={Boolean(date && today && date === today)}
          onPreviousDay={() => {
            if (date) setDate(shiftDate(date, -1));
            setSelectedLessonId("");
            setSelectedStatuses({});
          }}
          onNextDay={() => {
            if (date) setDate(shiftDate(date, 1));
            setSelectedLessonId("");
            setSelectedStatuses({});
          }}
          onOpenPicker={() => {
            if (date) setDatePickerOpen(true);
          }}
          onJumpToToday={
            today
              ? () => {
                  setDate(today);
                  setSelectedLessonId("");
                  setSelectedStatuses({});
                }
              : undefined
          }
        />

        {!canRecord ? (
          <EmptyState title={t("teacher_no_permission")} />
        ) : scheduleQuery.data && lessonsToday.length === 0 ? (
          <EmptyState
            title={t("teacher_no_lesson_today")}
            description={t("teacher_no_lesson_today_hint")}
          />
        ) : lessonsToday.length > 1 && !selectedLesson ? (
          <View className="gap-two">
            <Text className="text-sm font-semibold text-foreground">
              {t("teacher_select_lesson")}
            </Text>
            {lessonsToday.map(({ lesson, timeSlot, subject }) => {
              const isSelected = selectedLessonId === lesson.id;
              const subjectName = isArabic
                ? subject?.name_ar || subject?.name
                : subject?.name || subject?.name_ar;
              return (
                <Pressable
                  key={lesson.id}
                  accessibilityRole="button"
                  accessibilityState={{ selected: isSelected }}
                  onPress={() => {
                    setSelectedLessonId(lesson.id);
                    setSelectedStatuses({});
                  }}
                  className={`min-h-12 rounded-md border px-four py-three ${
                    isSelected
                      ? "border-primary bg-primary/10"
                      : "border-border bg-card"
                  }`}
                >
                  <Text className="text-sm font-semibold text-foreground">
                    {subjectName || t("domain_schedule")}
                  </Text>
                  <Text className="mt-one text-xs text-muted-foreground">
                    {timeSlot.start_time} – {timeSlot.end_time}
                  </Text>
                </Pressable>
              );
            })}
          </View>
        ) : !selectedLesson ? (
          <EmptyState
            title={t("teacher_select_lesson")}
            description={t("teacher_select_lesson_hint")}
          />
        ) : searchOpen ? (
          <View className="min-h-[48px] flex-row items-center gap-two rounded-md border border-primary/50 bg-card px-3 py-1.5">
            <Search size={16} color={theme.mutedForeground} />
            <TextInput
              value={searchQuery}
              onChangeText={setSearchQuery}
              placeholder={t("class_search_students")}
              placeholderTextColor={theme.mutedForeground}
              autoFocus
              returnKeyType="search"
              scrollEnabled={false}
              className="min-h-9 flex-1 py-1 text-sm text-foreground"
              style={{
                textAlign: isArabic ? "right" : "left",
                textAlignVertical: "center",
                includeFontPadding: false,
              }}
            />
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t("common_cancel")}
              hitSlop={8}
              onPress={() => {
                setSearchQuery("");
                setSearchOpen(false);
              }}
              className="h-8 w-8 items-center justify-center rounded-md bg-muted/60 active:opacity-75"
            >
              <XMark size={15} color={theme.foreground} />
            </Pressable>
          </View>
        ) : (
          <View className="min-h-[48px] flex-row items-center justify-between gap-two rounded-md border border-border bg-card px-3.5 py-2">
            <View className="min-w-0 flex-1 flex-row items-center gap-two">
              <Text
                numberOfLines={1}
                className="shrink text-sm font-semibold text-foreground"
              >
                {(isArabic
                  ? selectedLesson.subject?.name_ar ||
                    selectedLesson.subject?.name
                  : selectedLesson.subject?.name ||
                    selectedLesson.subject?.name_ar) || t("domain_schedule")}
              </Text>
              <Text className="font-mono text-xs text-muted-foreground">
                {selectedLesson.timeSlot.start_time} –{" "}
                {selectedLesson.timeSlot.end_time}
              </Text>
            </View>
            <Pressable
              accessibilityRole="button"
              accessibilityLabel={t("common_search")}
              hitSlop={8}
              onPress={() => setSearchOpen(true)}
              className="h-8 w-8 shrink-0 items-center justify-center rounded-md border border-border bg-background active:opacity-75"
            >
              <Search size={15} color={theme.foreground} />
            </Pressable>
          </View>
        )}
      </View>
    ),
    [
      canRecord,
      date,
      formatDate,
      isArabic,
      lessonsToday,
      scheduleQuery.data,
      searchOpen,
      searchQuery,
      selectedLesson,
      selectedLessonId,
      t,
      theme.foreground,
      theme.mutedForeground,
      today,
    ],
  );

  const bottomInset = Math.max(insets.bottom, 12) + 4;

  return (
    <View className="flex-1 bg-background">
      <Header
        floating
        title={t("teacher_mark_attendance")}
        showBack
        onBack={() => router.back()}
      />

      <View
        className="flex-1 px-4"
        style={{ paddingTop: insets.top + FLOATING_HEADER_OFFSET }}
      >
        {isPending ? (
          <SkeletonAttendanceScreen rows={5} />
        ) : !classId || isError ? (
          <ErrorState
            title={t("common_error")}
            description={
              classQuery.isInScope ? undefined : t("class_access_denied")
            }
            onRetry={classQuery.isInScope ? refreshAll : undefined}
          />
        ) : (
          <FlatList
            data={selectedLesson && canRecord ? filteredRoster : []}
            keyExtractor={keyExtractor}
            renderItem={renderItem}
            ListHeaderComponent={listHeader}
            ListEmptyComponent={
              selectedLesson && canRecord ? (
                <EmptyState title={t("teacher_no_students")} />
              ) : undefined
            }
            showsVerticalScrollIndicator={false}
            initialNumToRender={12}
            maxToRenderPerBatch={10}
            windowSize={7}
            removeClippedSubviews
            keyboardShouldPersistTaps="handled"
            refreshControl={
              <RefreshControl
                refreshing={
                  classQuery.isRefetching || attendanceQuery.isRefetching
                }
                onRefresh={refreshAll}
                tintColor={theme.primary}
                colors={[theme.primary]}
              />
            }
            contentContainerStyle={{
              paddingBottom: showFloatingActionBar ? bottomInset + 84 : 40,
            }}
          />
        )}
      </View>

      {/* Centered Floating Bottom Bar: Mark All Present + Save */}
      {showFloatingActionBar ? (
        <View
          pointerEvents="box-none"
          className="absolute inset-x-0 bottom-0 z-40 items-center px-4"
          style={{ paddingBottom: bottomInset }}
        >
          <View
            className="flex-row items-center gap-2 rounded-full border border-border bg-card p-1.5"
            style={{
              shadowColor: "#000",
              shadowOffset: { width: 0, height: 4 },
              shadowOpacity: 0.08,
              shadowRadius: 12,
              elevation: 4,
            }}
          >
            <Pressable
              accessibilityRole="button"
              onPress={markAllPresent}
              className="h-11 flex-row items-center justify-center gap-1.5 rounded-full border border-border bg-background px-4 active:scale-[0.98] active:opacity-80"
            >
              <Check size={15} color={theme.foreground} />
              <Text
                numberOfLines={1}
                className="text-sm font-semibold text-foreground"
              >
                {t("teacher_mark_all_present")}
              </Text>
            </Pressable>

            <Pressable
              accessibilityRole="button"
              disabled={
                markedCount === 0 ||
                attendanceQuery.isPending ||
                !selectedLesson ||
                mutation.isPending
              }
              onPress={() => void saveAttendance()}
              className={`h-11 flex-row items-center justify-center gap-1.5 rounded-full px-5 active:scale-[0.98] active:opacity-85 ${
                markedCount === 0 ||
                attendanceQuery.isPending ||
                !selectedLesson
                  ? "bg-primary/40"
                  : "bg-primary"
              }`}
            >
              {mutation.isPending ? (
                <LoadingIndicator size="sm" color="#ffffff" />
              ) : null}
              <Text
                numberOfLines={1}
                className="text-sm font-semibold text-primary-foreground"
              >
                {t("teacher_save_attendance")}
                {markedCount > 0 ? ` (${markedCount})` : ""}
              </Text>
            </Pressable>
          </View>
        </View>
      ) : null}

      <DateTimePickerDrawer
        visible={datePickerOpen}
        mode="date"
        value={date ? new Date(`${date}T00:00:00`) : new Date()}
        onCancel={() => setDatePickerOpen(false)}
        onConfirm={(selected) => {
          const y = selected.getFullYear();
          const m = String(selected.getMonth() + 1).padStart(2, "0");
          const d = String(selected.getDate()).padStart(2, "0");
          setDate(`${y}-${m}-${d}`);
          setSelectedLessonId("");
          setSelectedStatuses({});
          setDatePickerOpen(false);
        }}
      />
    </View>
  );
}
