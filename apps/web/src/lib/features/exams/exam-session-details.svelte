<script lang="ts">
import * as m from "$lib/paraglide/messages";
import {
  createMutation,
  createQuery,
  useQueryClient,
} from "@tanstack/svelte-query";
import { formatDate } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import {
  OrbisGrid,
  type ActionItem,
  type GridActionEvent,
  type OrbisColumnDef,
  type SelectionSnapshot,
} from "@orbis/svelte-grid";
import { ArrowLeft } from "@orbis/icons";
import { toast } from "@orbis/ui";
import { getLocale, localizeHref } from "$lib/paraglide/runtime";
import { Card } from "@orbis/ui/card";

import ExamStatusBadge from "$lib/features/exams/components/status-badge.svelte";
import ExamProctorAssignSheet from "$lib/features/exams/components/exam-proctor-assign-sheet.svelte";
import SecretGradeFileImport from "$lib/features/exams/components/secret-grade-file-import.svelte";
import SubjectAddSheet from "$lib/features/exams/components/subject-add-sheet.svelte";
import BulkSubjectAddSheet from "$lib/features/exams/components/bulk-subject-add-sheet.svelte";
import SessionCreateSheet from "$lib/features/exams/components/session-create-sheet.svelte";
import PrintDialog from "$lib/shared/components/print-dialog.svelte";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import { api, extractErrorMessage, queryKeys } from "$lib/api";
import { loadSessionDetails } from "./session-details-loader";
import { aiContext, confirmStore, effectiveContext } from "$lib/stores";
import SplitActionMenu, {
  type SplitActionItem,
} from "$lib/shared/components/split-action-menu.svelte";

let { orgId, sessionId }: { orgId: string; sessionId: string } = $props();

// State
let printDialogOpen = $state(false);
let selectedSeatIds = $state<Set<string>>(new Set());

function handleSeatingSelection(selection: SelectionSnapshot) {
  selectedSeatIds = new Set(selection.ids);
}

function handleSeatingGridAction(event: GridActionEvent) {
  if (event.actionId === "toggle-select") {
    const id = String(event.row.id);
    const next = new Set(selectedSeatIds);
    if (event.selected) next.add(id);
    else next.delete(id);
    selectedSeatIds = next;
    return;
  }

  if (event.actionId === "select-all") {
    selectedSeatIds = event.selected
      ? new Set(event.selectedIds ?? [])
      : new Set();
    return;
  }

  if (event.actionId === "delete") {
    handleDeleteSeating(String(event.row.id));
  }
}

const selectedSeatingContexts = $derived.by(() => {
  return seatingNumbers
    .filter((sn) => selectedSeatIds.has(String(sn.id)))
    .map((sn) => {
      const room = roomById.get(String(sn.room_id));
      return {
        exam: {
          seatingNumber: sn.seating_number,
          hallName: room?.name_ar || room?.name || "",
          deskNumber: "",
          sessionName: session?.name ?? "",
        },
        student: {
          name: getStudentName(sn.student_id),
          studentNumber: sn.seating_number,
          className: getStudentSectionName(sn.student_id),
          level: getStudentLevel(sn.student_id),
        },
      };
    });
});

const selectedSeatingLabels = $derived.by(() => {
  return seatingNumbers
    .filter((sn) => selectedSeatIds.has(String(sn.id)))
    .map((sn) => `${getStudentName(sn.student_id)} (${sn.seating_number})`);
});

let activeTab = $state("subjects");
let isSubjectSheetOpen = $state(false);
let isBulkSubjectSheetOpen = $state(false);
let isEditSheetOpen = $state(false);
let isProctorAssignSheetOpen = $state(false);

const canRevealSecrets = $derived(
  effectiveContext.hasPermission("secret_number:reveal"),
);
const canWriteGrades = $derived(effectiveContext.hasPermission("grade:write"));
const canApproveGrades = $derived(effectiveContext.hasPermission("grade:approve"));
const canEditSession = $derived(
  effectiveContext.hasPermission("exam_session:write"),
);
const canAssignProctors = $derived(
  effectiveContext.hasPermission("proctor:assign"),
);
const canManageRooms = $derived(
  effectiveContext.hasPermission("schedule:write"),
);
const canChangeSessionStatus = $derived(
  effectiveContext.hasPermission("exam_session:activate"),
);

const queryClient = useQueryClient();
const sessionDetailsQuery = createQuery(() => ({
  queryKey: [...queryKeys.exam.details(orgId, sessionId), canRevealSecrets],
  queryFn: () => loadSessionDetails(sessionId, canRevealSecrets),
  enabled: Boolean(orgId && sessionId),
  staleTime: 30_000,
}));
const sessionDetails = $derived(sessionDetailsQuery.data);
const session = $derived(sessionDetails?.session ?? null);
const canSchedule = $derived(
  effectiveContext.hasPermission("exam_schedule:write") &&
    (session?.status === "draft" || session?.status === "scheduled"),
);
const canGenerateSeating = $derived(
  effectiveContext.hasPermission("seating_number:generate") &&
    (session?.status === "draft" || session?.status === "scheduled" || session?.status === "active"),
);
const canGenerateSecrets = $derived(
  effectiveContext.hasPermission("secret_number:generate") &&
    (session?.status === "draft" || session?.status === "scheduled" || session?.status === "active"),
);
const canDeleteIssuedNumbers = $derived(
  canGenerateSeating &&
    (session?.status === "draft" || session?.status === "scheduled"),
);
const subjects = $derived(sessionDetails?.sectionSubjects ?? []);
const sectionSubjects = $derived(sessionDetails?.sectionSubjects ?? []);
const schedules = $derived(sessionDetails?.schedules ?? []);
const seatingNumbers = $derived(sessionDetails?.seatingNumbers ?? []);
const secretNumbers = $derived(sessionDetails?.secretNumbers ?? []);
const students = $derived(sessionDetails?.students ?? []);
const enrollments = $derived(sessionDetails?.enrollments ?? []);
const pendingEnrollmentCount = $derived(sessionDetails?.pendingEnrollmentCount ?? 0);
const teachers = $derived(sessionDetails?.teachers ?? []);
const proctors = $derived(sessionDetails?.proctors ?? []);
const rooms = $derived(sessionDetails?.rooms ?? []);
const classes = $derived(sessionDetails?.classes ?? []);
const schoolSubjects = $derived(sessionDetails?.schoolSubjects ?? []);
const seatCountByRoomId = $derived.by(() => {
  const counts = new Map<string, number>();
  for (const seat of seatingNumbers) {
    const roomId = String(seat.room_id ?? "");
    counts.set(roomId, (counts.get(roomId) ?? 0) + 1);
  }
  return counts;
});
const halls = $derived(
  rooms
    .filter((room: any) => room.is_exam_hall)
    .map((room: any) => ({
      room_id: room.id,
      capacity: room.capacity,
      allocated_count: seatCountByRoomId.get(String(room.id)) ?? 0,
    })),
);
const hallByRoomId = $derived(
  new Map(halls.map((hall) => [String(hall.room_id), hall])),
);
const isLoading = $derived(sessionDetailsQuery.isLoading);

const sessionStatusMutation = createMutation(() => ({
  mutationFn: (status: string) => api.updateExamSession(sessionId, { status }),
  onSuccess: async () => {
    await Promise.all([
      queryClient.invalidateQueries({
        queryKey: queryKeys.exam.details(orgId, sessionId),
      }),
      ...(session?.period_id
        ? [
            queryClient.invalidateQueries({
              queryKey: queryKeys.exam.sessions(session.period_id),
            }),
          ]
        : []),
    ]);
  },
}));

const activeSchedules = $derived(schedules);

const subjectById = $derived(
  new Map(schoolSubjects.map((s: any) => [String(s.id), s])),
);
const classById = $derived(
  new Map(classes.map((c: any) => [String(c.id), c])),
);
const sectionSubjectById = $derived(
  new Map(sectionSubjects.map((ss: any) => [String(ss.id), ss])),
);
const studentById = $derived(
  new Map(students.map((s: any) => [String(s.student?.id ?? s.id), s])),
);
const enrollmentByStudentId = $derived(
  new Map(enrollments.map((e: any) => [String(e.student_id), e])),
);
const candidateStudents = $derived(
  students.filter((student) =>
    enrollmentByStudentId.has(String(student.student.id)),
  ),
);
const seatedStudentIds = $derived(
  new Set(seatingNumbers.map((seat) => String(seat.student_id))),
);
const pendingCandidates = $derived(
  candidateStudents.filter((student) =>
    !seatedStudentIds.has(String(student.student.id)),
  ),
);
const roomById = $derived(
  new Map(rooms.map((r: any) => [String(r.id), r])),
);
const teacherById = $derived(
  new Map(teachers.map((t: any) => [String(t.id), t])),
);
const scheduleById = $derived(
  new Map(schedules.map((s: any) => [String(s.id), s])),
);
const scheduleBySectionSubjectId = $derived(
  new Map(schedules.map((s: any) => [String(s.section_subject_id), s])),
);

function getSubjectName(subjectId: string) {
  const sub = subjectById.get(String(subjectId));
  return sub ? sub.name_ar || sub.name : subjectId;
}

function getClassName(classId: string) {
  const cls = classById.get(String(classId));
  return cls ? cls.name_ar || cls.name : classId;
}

function getSectionSubject(sectionSubjectId: string) {
  return sectionSubjectById.get(String(sectionSubjectId));
}

function getScheduleSubjectName(schedule: any) {
  const sectionSubject = getSectionSubject(schedule.section_subject_id);
  return sectionSubject
    ? getSubjectName(sectionSubject.subject_id)
    : m.common_word_subject();
}

function getScheduleSectionName(schedule: any) {
  const sectionSubject = getSectionSubject(schedule.section_subject_id);
  return sectionSubject
    ? getClassName(sectionSubject.section_id)
    : m.common_table_class();
}

function getStudentName(studentId: string) {
  const student = studentById.get(String(studentId));
  return (
    student?.person?.full_name_ar ||
    student?.person?.full_name ||
    student?.student?.student_number ||
    student?.student_number ||
    ""
  );
}

function getStudentEnrollment(studentId: string) {
  return enrollmentByStudentId.get(String(studentId));
}

function getStudentSectionName(studentId: string) {
  const enrollment = getStudentEnrollment(studentId);
  const section = enrollment
    ? classById.get(String(enrollment.section_id))
    : undefined;
  return section?.name_ar || section?.name || "";
}

function getStudentLevel(studentId: string) {
  const enrollment = getStudentEnrollment(studentId);
  const section = enrollment
    ? classById.get(String(enrollment.section_id))
    : undefined;
  return section?.level || "";
}

const tabs = $derived([
  {
    id: "subjects",
    label: m.common_exams_detail_subjects(),
    count: subjects.length,
  },
  {
    id: "schedule",
    label: m.common_exams_detail_schedule(),
    count: activeSchedules.length,
  },
  {
    id: "seating",
    label: m.common_exams_detail_seating(),
    count: candidateStudents.length,
  },
  ...(canRevealSecrets
    ? [
        {
          id: "secrets",
          label: m.operations_ui_secret_numbers(),
          count: secretNumbers.length,
        },
      ]
    : []),
  ...(canWriteGrades || canApproveGrades
    ? [{ id: "secret_grading", label: getLocale() === "ar" ? "الرصد السري" : "Secret marking", count: schedules.length }]
    : []),
  {
    id: "halls",
    label: m.common_exams_stat_halls(),
    count: halls.length,
  },
  {
    id: "proctors",
    label: m.common_exams_stat_proctors(),
    count: proctors.length,
  },
]);

const primaryHeaderAction = $derived.by(() => {
  switch (activeTab) {
    case "subjects":
    case "schedule":
      return {
        label: m.common_exams_subjects_add(),
        disabled: isLoading || !canSchedule,
        onSelect: () => (isSubjectSheetOpen = true),
      };
    case "secrets":
      return {
        label: m.operations_ui_secret_numbers(),
        disabled:
          isLoading ||
          !canGenerateSecrets ||
          schedules.length === 0 ||
          candidateStudents.length === 0,
        onSelect: handleGenerateSecrets,
      };
    case "halls":
      return {
        label: m.common_exams_actions_generate_seating(),
        disabled: isLoading || !canGenerateSeating || !pendingCandidates.length,
        onSelect: handleGenerateSeating,
      };
    case "proctors":
      return {
        label: m.common_exams_actions_assign_proctors(),
        disabled: isLoading || !canAssignProctors || !schedules.length,
        onSelect: () => (isProctorAssignSheetOpen = true),
      };
    case "seating":
    default:
      return {
        label: m.operations_ui_seating_numbers(),
        disabled: isLoading || !canGenerateSeating || !pendingCandidates.length,
        onSelect: handleGenerateSeating,
      };
  }
});

const headerActions = $derived.by(() => {
  const actions: SplitActionItem[] = [
    {
      id: "add-subject",
      label: m.common_exams_subjects_add(),
      disabled: !canSchedule,
      onSelect: () => (isSubjectSheetOpen = true),
    },
    {
      id: "add-subjects-bulk",
      label: getLocale() === "ar" ? "إضافة المواد جماعيًا" : "Add subjects in bulk",
      disabled: !canSchedule,
      onSelect: () => (isBulkSubjectSheetOpen = true),
    },
    {
      id: "committee-distribution",
      label: m.common_exams_stat_halls(),
      onSelect: () => (activeTab = "halls"),
    },
    {
      id: "seating-numbers",
      label: m.operations_ui_seating_numbers(),
      disabled: !canGenerateSeating || !pendingCandidates.length,
      onSelect: handleGenerateSeating,
    },
    {
      id: "assign-proctors",
      label: m.common_exams_actions_assign_proctors(),
      disabled: !canAssignProctors || !schedules.length,
      onSelect: () => (isProctorAssignSheetOpen = true),
    },
  ];

  if (canGenerateSecrets) {
    actions.push({
      id: "secret-numbers",
      label: m.operations_ui_secret_numbers(),
      disabled: schedules.length === 0 || students.length === 0,
      onSelect: handleGenerateSecrets,
    });
  }

  if (canEditSession) {
    actions.push({
      id: "edit-session",
      label: m.common_action_edit(),
      separatorBefore: true,
      onSelect: () => (isEditSheetOpen = true),
    });
  }

  if (canChangeSessionStatus && session && ["draft", "scheduled", "active", "grading"].includes(session.status)) {
    const completesSession = session.status === "active" || session.status === "grading";
    actions.push({
      id: "change-session-status",
      label: completesSession
        ? m.operations_ui_exam_session_complete()
        : m.operations_ui_exam_session_activate(),
      destructive: completesSession,
      disabled: sessionStatusMutation.isPending,
      separatorBefore: !canEditSession,
      onSelect: handleActivate,
    });
  }

  return actions;
});

const subjectGridSource = $derived(
  activeTab === "subjects"
    ? sectionSubjects.map((sectionSubject: any, index: number) => {
        const teacher = sectionSubject.instructor_id
          ? teacherById.get(String(sectionSubject.instructor_id))
          : undefined;
        const schedule = scheduleBySectionSubjectId.get(
          String(sectionSubject.id),
        );
        return {
          ...sectionSubject,
          __idx: index + 1,
          subject_name: getSubjectName(sectionSubject.subject_id),
          section_name: getClassName(sectionSubject.section_id),
          teacher_display:
            teacher?.full_name_ar || teacher?.full_name || "—",
          schedule_display: schedule
            ? `${formatDate(schedule.exam_date, "date") || schedule.exam_date} · ${schedule.start_time}–${schedule.end_time}`
            : "—",
        };
      })
    : [],
);

const subjectColumns: OrbisColumnDef[] = [
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    readonly: true,
    align: "center",
  },
  {
    pin: "colPinStart",
    id: "subject_name",
    prop: "subject_name",
    header: m.common_word_subject(),
    name: m.common_word_subject(),
    flex: 1,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "section_name",
    prop: "section_name",
    header: m.common_table_class(),
    name: m.common_table_class(),
    width: 170,
    size: 170,
    readonly: true,
  },
  {
    id: "teacher_display",
    prop: "teacher_display",
    header: m.operations_ui_exam_subject_teacher(),
    name: m.operations_ui_exam_subject_teacher(),
    width: 180,
    size: 180,
    readonly: true,
  },
  {
    id: "schedule_display",
    prop: "schedule_display",
    header: m.common_exams_detail_schedule(),
    name: m.common_exams_detail_schedule(),
    width: 190,
    size: 190,
    readonly: true,
    cellClass: "font-mono text-xs",
  },
];

const scheduleGridSource = $derived(
  activeTab === "schedule"
    ? activeSchedules.map((schedule, index) => ({
        ...schedule,
        __idx: index + 1,
        subject_name: getScheduleSubjectName(schedule),
        section_name: getScheduleSectionName(schedule),
      }))
    : [],
);

const scheduleActions: ActionItem[] = [
  {
    id: "delete",
    label: m.common_action_delete(),
    variant: "destructive",
    visible: () => canSchedule,
  },
];

const scheduleColumns: OrbisColumnDef[] = [
  { id: "__idx", prop: "__idx", header: "#", width: 48, readonly: true },
  { id: "exam_date", prop: "exam_date", header: m.academics_exams_sessions_sessionId_day_date(), type: "date", width: 165, readonly: true, sort: true },
  { id: "start_time", prop: "start_time", header: getLocale() === "ar" ? "من" : "From", width: 110, readonly: true, sort: true },
  { id: "end_time", prop: "end_time", header: getLocale() === "ar" ? "إلى" : "To", width: 110, readonly: true },
  { id: "subject_name", prop: "subject_name", header: m.common_word_subject(), flex: 1, readonly: true, sort: true },
  { id: "section_name", prop: "section_name", header: m.common_table_class(), width: 180, readonly: true, sort: true },
  { id: "actions", prop: "actions", header: "", type: "action", width: 70, readonly: true, meta: { items: scheduleActions } },
];

function handleScheduleGridAction(event: GridActionEvent) {
  if (event.actionId === "delete") void handleDeleteSchedule(String(event.row.id));
}

const seatActions: ActionItem[] = [
  {
    id: "delete",
    label: m.common_action_delete(),
    variant: "destructive",
    visible: () => canDeleteIssuedNumbers,
  },
];

const candidateGridSource = $derived(
  activeTab === "seating"
    ? pendingCandidates.map((student, index) => {
        const studentId = String(student.student.id);
        const enrollment = enrollmentByStudentId.get(studentId);
        const section = enrollment?.section_id
          ? classById.get(String(enrollment.section_id))
          : undefined;
        return {
          id: studentId,
          __idx: index + 1,
          student_number: student.student?.student_number ?? "—",
          student_name: student.person?.full_name_ar || student.person?.full_name || "—",
          section_name: section?.name_ar || section?.name || "—",
        };
      })
    : [],
);

const candidateColumns: OrbisColumnDef[] = [
  { id: "__idx", prop: "__idx", header: "#", name: "#", width: 48, size: 48, readonly: true },
  { id: "student_number", prop: "student_number", header: getLocale() === "ar" ? "رقم الطالب" : "Student number", name: getLocale() === "ar" ? "رقم الطالب" : "Student number", width: 145, size: 145, readonly: true },
  { id: "student_name", prop: "student_name", header: m.common_word_student(), name: m.common_word_student(), flex: 1, readonly: true },
  { id: "section_name", prop: "section_name", header: m.common_table_class(), name: m.common_table_class(), width: 160, size: 160, readonly: true },
];

const seatingGridSource = $derived(
  activeTab === "seating"
    ? seatingNumbers.map((seat: any, index: number) => {
        const studentId = String(seat.student_id);
        const student = studentById.get(studentId);
        const enrollment = enrollmentByStudentId.get(studentId);
        const section = enrollment
          ? classById.get(String(enrollment.section_id))
          : undefined;
        const room = roomById.get(String(seat.room_id));
        return {
          ...seat,
          __idx: index + 1,
          student_name_display:
            student?.person?.full_name_ar ||
            student?.person?.full_name ||
            student?.student?.student_number ||
            student?.student_number ||
            "—",
          room_display: room?.name_ar || room?.name || "—",
          class_display: section?.name_ar || section?.name || "—",
          level_display: section?.level || "—",
        };
      })
    : [],
);

const seatingColumns: OrbisColumnDef[] = [
  {
    id: "__selected",
    prop: "__selected",
    header: "",
    name: "",
    width: 40,
    size: 40,
    readonly: true,
    align: "center",
  },
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    readonly: true,
    align: "center",
  },
  {
    id: "seating_number",
    prop: "seating_number",
    header: m.academics_exams_seat_number(),
    name: m.academics_exams_seat_number(),
    width: 130,
    size: 130,
    type: "number",
    readonly: true,
    cellClass: "font-mono font-semibold text-primary",
  },
  {
    id: "room_display",
    prop: "room_display",
    header: m.common_lesson_label_room(),
    name: m.common_lesson_label_room(),
    width: 130,
    size: 130,
    readonly: true,
  },
  {
    id: "student_name_display",
    prop: "student_name_display",
    header: m.common_word_student(),
    name: m.common_word_student(),
    flex: 1,
    readonly: true,
  },
  {
    id: "class_display",
    prop: "class_display",
    header: m.common_table_class(),
    name: m.common_table_class(),
    width: 130,
    size: 130,
    readonly: true,
  },
  {
    id: "level_display",
    prop: "level_display",
    header: m.academics_exams_level(),
    name: m.academics_exams_level(),
    width: 110,
    size: 110,
    readonly: true,
  },
  {
    id: "actions",
    prop: "actions",
    header: m.common_action_delete(),
    name: m.common_action_delete(),
    width: 76,
    size: 76,
    type: "action",
    readonly: true,
    align: "center",
    meta: { items: seatActions },
  },
];

const secretGridSource = $derived(
  activeTab === "secrets"
    ? secretNumbers.map((secret: any, index: number) => {
        const schedule = scheduleById.get(String(secret.exam_schedule_id));
        return {
          ...secret,
          __idx: index + 1,
          student_display: getStudentName(secret.student_id) || "—",
          subject_display: schedule ? getScheduleSubjectName(schedule) : "—",
          section_display: schedule ? getScheduleSectionName(schedule) : "—",
          date_display: schedule ? formatDate(schedule.exam_date) : "—",
        };
      })
    : [],
);

const secretColumns: OrbisColumnDef[] = [
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    readonly: true,
    align: "center",
  },
  {
    id: "secret_number",
    prop: "secret_number",
    header: m.operations_ui_secret_numbers(),
    name: m.operations_ui_secret_numbers(),
    width: 160,
    size: 160,
    readonly: true,
    cellClass: "font-mono font-semibold text-primary",
  },
  {
    pin: "colPinStart",
    id: "student_display",
    prop: "student_display",
    header: m.common_word_student(),
    name: m.common_word_student(),
    flex: 1,
    readonly: true,
  },
  {
    id: "subject_display",
    prop: "subject_display",
    header: m.common_word_subject(),
    name: m.common_word_subject(),
    flex: 1,
    readonly: true,
  },
  {
    id: "section_display",
    prop: "section_display",
    header: m.common_table_class(),
    name: m.common_table_class(),
    width: 140,
    size: 140,
    readonly: true,
  },
  {
    id: "date_display",
    prop: "date_display",
    header: m.academics_exams_sessions_sessionId_day_date(),
    name: m.academics_exams_sessions_sessionId_day_date(),
    width: 130,
    size: 130,
    readonly: true,
  },
];

const proctorActions: ActionItem[] = [
  {
    id: "delete",
    label: m.operations_ui_cancel_proctor_assignment(),
    variant: "destructive",
  },
];

const proctorGridSource = $derived(
  activeTab === "proctors"
    ? proctors.map((proctor: any) => {
        const teacher = teacherById.get(String(proctor.teacher_id));
        const room = roomById.get(String(proctor.room_id));
        return {
          ...proctor,
          teacher_display:
            teacher?.full_name_ar ||
            teacher?.full_name ||
            proctor.teacher_id ||
            "—",
          hall_display:
            room?.name_ar || room?.name || proctor.room_id || "—",
          role_display: proctor.is_chief
            ? m.operations_ui_proctor_chief()
            : m.academics_exams_proctor(),
        };
      })
    : [],
);

const proctorColumns: OrbisColumnDef[] = [
  {
    pin: "colPinStart",
    id: "teacher_display",
    prop: "teacher_display",
    header: m.academics_exams_proctor(),
    name: m.academics_exams_proctor(),
    flex: 1,
    readonly: true,
  },
  {
    id: "hall_display",
    prop: "hall_display",
    header: m.academics_exams_committee(),
    name: m.academics_exams_committee(),
    width: 150,
    size: 150,
    readonly: true,
  },
  {
    id: "role_display",
    prop: "role_display",
    header: m.common_user_form_role(),
    name: m.common_user_form_role(),
    width: 140,
    size: 140,
    readonly: true,
  },
  {
    id: "actions",
    prop: "actions",
    header: m.common_action_delete(),
    name: m.common_action_delete(),
    width: 76,
    size: 76,
    type: "action",
    readonly: true,
    align: "center",
    meta: { items: proctorActions },
  },
];

$effect(() => {
  aiContext.setContext({
    domain: "exam",
    pageName: "Exam Session Details",
    recordId: sessionId,
    metadata: {
      sessionName: session?.name || "",
      status: session?.status || "",
      subjectsCount: subjects.length,
      schedulesCount: activeSchedules.length,
    },
  });
  return () => aiContext.clearContext();
});

async function loadSession() {
  await queryClient.invalidateQueries({
    queryKey: queryKeys.exam.details(orgId, sessionId),
  });
}

async function handleGenerateSeating() {
  if (!canGenerateSeating) return;
  try {
    const studentIds = pendingCandidates.map((student) => String(student.student.id));
    if (!studentIds.length) {
      toast.error(
        candidateStudents.length === 0
          ? m.operations_ui_seating_no_students()
          : m.operations_ui_seating_all_assigned(),
      );
      return;
    }
    const existingSequenceNumbers = seatingNumbers
      .map((seat: any) =>
        Number(String(seat.seating_number).replace(/^SEAT-/, "")),
      )
      .filter(Number.isFinite);
    const nextNumber = Math.max(1000, ...existingSequenceNumbers) + 1;
    const roomIds = rooms
      .filter((room: any) => room.is_exam_hall)
      .map((room: any) => room.id);

    const promise = api.generateSeating({
      exam_session_id: sessionId,
      student_ids: studentIds,
      room_ids: roomIds,
      prefix: "SEAT-",
      start_number: nextNumber,
    });

    toast.promise(promise, {
      loading: m.operations_ui_seating_generating(),
      success: m.operations_ui_seating_generate_success(),
      error: (err) =>
        (err as any)?.message || m.operations_ui_seating_generate_error(),
    });

    await promise;
    await loadSession();
  } catch (err) {
    console.error("Failed to generate seating", err);
  }
}

async function handleGenerateSecrets() {
  try {
    if (!schedules.length) {
      toast.error(m.operations_ui_secrets_no_schedules());
      return;
    }
    if (!students.length) {
      toast.error(m.operations_ui_secrets_no_students());
      return;
    }

    const pendingSecrets = await Promise.all(
      schedules.map(async (schedule: any) => {
        const sectionSubject = getSectionSubject(schedule.section_subject_id);
        if (!sectionSubject) {
          throw new Error(
            `Scheduled exam ${schedule.id} references an unavailable section subject`,
          );
        }

        const eligibleStudentIds = new Set(
          enrollments
            .filter(
              (enrollment: any) =>
                enrollment.status === "active" &&
                String(enrollment.section_id) ===
                  String(sectionSubject.section_id),
            )
            .map((enrollment: any) => String(enrollment.student_id)),
        );
        const scheduleStudents = students
          .map((student: any) => String(student.student?.id ?? student.id))
          .filter((studentId: string) => eligibleStudentIds.has(studentId));
        return { schedule, studentIds: scheduleStudents };
      }),
    );

    const assignments = pendingSecrets.filter(
      (pending) => pending.studentIds.length > 0,
    );
    if (assignments.length === 0) {
      toast.info(m.operations_ui_secrets_all_assigned());
      return;
    }

    const promise = Promise.all(
      assignments.map(({ schedule, studentIds }) =>
        api.generateSecrets({
          exam_schedule_id: schedule.id,
          student_ids: studentIds,
        }),
      ),
    );
    toast.promise(promise, {
      loading: m.operations_ui_secrets_generating(),
      success: (generated) =>
        generated.flat().length === 0
          ? m.operations_ui_secrets_all_assigned()
          : m.operations_ui_secrets_generate_success(),
      error: (err) =>
        (err as any)?.message || m.operations_ui_secrets_generate_error(),
    });

    await promise;
    await loadSession();
  } catch (err) {
    console.error("Failed to generate secrets", err);
  }
}

async function handleDeleteSchedule(scheduleId: string) {
  if (!canSchedule) return;
  const confirmed = await confirmStore.prompt({
    title: m.operations_ui_delete_question_title(),
    description: m.academics_exams_sessions_sessionId_are_you_sure_you_want(),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;
  const promise = api.deleteExamSchedule(scheduleId);
  toast.promise(promise, {
    loading: m.academics_exams_sessions_sessionId_deleting_scheduled_exam(),
    success: m.academics_exams_sessions_sessionId_deleted_exam_successfully(),
    error: (err: any) =>
      (err as any)?.message || m.operations_ui_exam_delete_error(),
  });
  try {
    await promise;
    await loadSession();
  } catch (err) {
    console.error(err);
  }
}

async function handleActivate() {
  if (!session) return;
  const targetStatus =
    session.status === "draft" || session.status === "scheduled"
      ? "active"
      : session.status === "active" || session.status === "grading"
        ? "completed"
        : null;
  if (!targetStatus) return;
  const confirmed = await confirmStore.prompt({
    title:
      targetStatus === "completed"
        ? m.operations_ui_exam_session_complete()
        : m.operations_ui_exam_session_activate(),
    description: m.operations_ui_exam_session_status_confirm(),
    confirmText:
      targetStatus === "completed"
        ? m.operations_ui_exam_session_complete()
        : m.operations_ui_exam_session_activate(),
    variant: targetStatus === "completed" ? "destructive" : "default",
  });
  if (!confirmed) return;

  const promise = sessionStatusMutation.mutateAsync(targetStatus);

  toast.promise(promise, {
    loading: m.operations_ui_exam_session_status_updating(),
    success:
      targetStatus === "completed"
        ? m.operations_ui_exam_session_complete()
        : m.operations_ui_exam_session_activate(),
    error: (err) =>
      (err as any)?.message ||
      m.operations_ui_exam_session_status_update_error(),
  });

  try {
    await promise;
  } catch (err) {
    console.error(err);
  }
}

async function handleDeleteSeating(seatingId: string) {
  if (!canDeleteIssuedNumbers) return;

  const confirmed = await confirmStore.prompt({
    title: m.operations_ui_seating_delete_title(),
    description: m.operations_ui_seating_delete_confirm(),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;
  const promise = api.deleteSeating(seatingId);
  toast.promise(promise, {
    loading: m.operations_ui_seating_deleting(),
    success: m.operations_ui_seating_delete_success(),
    error: (err: any) =>
      (err as any)?.message || m.operations_ui_seating_delete_error(),
  });
  try {
    await promise;
    await loadSession();
    selectedSeatIds = new Set(
      [...selectedSeatIds].filter((id) => id !== seatingId),
    );
  } catch (err) {
    console.error(err);
  }
}

async function handleDeleteSelectedSeating() {
  if (!canDeleteIssuedNumbers) return;

  const seatingIdSet = new Set(seatingNumbers.map((seat: any) => String(seat.id)));
  const seatingIds = [...selectedSeatIds].filter((id) => seatingIdSet.has(id));
  if (seatingIds.length === 0) {
    selectedSeatIds = new Set();
    return;
  }

  const confirmed = await confirmStore.prompt({
    title: m.operations_ui_seating_delete_title(),
    description: m.operations_ui_seating_bulk_delete_confirm({
      count: seatingIds.length,
    }),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;

  let failedIds: string[] = [];
  const promise = Promise.allSettled(
    seatingIds.map((id) => api.deleteSeating(id)),
  ).then((results) => {
    failedIds = seatingIds.filter(
      (_id, index) => results[index].status === "rejected",
    );
    if (failedIds.length > 0) {
      throw new Error(m.operations_ui_seating_delete_error());
    }
    return results;
  });
  toast.promise(promise, {
    loading: m.operations_ui_seating_deleting(),
    success: (results) =>
      m.operations_ui_seating_bulk_delete_success({
        count: results.length,
      }),
    error: () => m.operations_ui_seating_delete_error(),
  });

  try {
    await promise;
    selectedSeatIds = new Set();
    await loadSession();
  } catch (err) {
    console.error("Failed to delete selected seating assignments", err);
    selectedSeatIds = new Set(failedIds);
    await loadSession();
  }
}

async function handleDeleteProctor(proctorId: string) {
  if (!canAssignProctors) return;
  const confirmed = await confirmStore.prompt({
    title: m.operations_ui_proctor_assignment_cancel_title(),
    description: m.operations_ui_proctor_assignment_cancel_confirm(),
    confirmText: m.operations_ui_proctor_assignment_cancel(),
    variant: "destructive",
  });
  if (!confirmed) return;
  const promise = api.deleteProctor(proctorId);
  toast.promise(promise, {
    loading: m.operations_ui_proctor_assignment_cancelling(),
    success: m.operations_ui_proctor_assignment_cancel_success(),
    error: (err: any) =>
      (err as any)?.message ||
      m.operations_ui_proctor_assignment_cancel_error(),
  });
  try {
    await promise;
    await loadSession();
  } catch (err) {
    console.error(err);
  }
}

async function handleToggleHall(room: any) {
  if (!canManageRooms) return;
  const isActivating = !room.is_exam_hall;
  const promise = api.updateRoom(room.id, { is_exam_hall: isActivating });

  toast.promise(promise, {
    loading: isActivating
      ? m.operations_ui_exam_room_activating({
          room: room.name_ar || room.name,
        })
      : m.operations_ui_exam_room_deactivating({
          room: room.name_ar || room.name,
        }),
    success: isActivating
      ? m.operations_ui_exam_room_activate_success()
      : m.operations_ui_exam_room_deactivate_success(),
    error: (err) =>
      (err as any)?.message ||
      (isActivating
        ? m.operations_ui_exam_room_activate_error()
        : m.operations_ui_exam_room_deactivate_error()),
  });

  try {
    await promise;
    await loadSession();
  } catch (err) {
    console.error("Failed to update exam hall availability", err);
  }
}
</script>

<div class="flex h-full w-full min-w-0 max-w-full flex-col overflow-hidden bg-background text-start select-none">
	{#if isLoading}
		<div class="flex flex-col gap-4 p-6">
			<Skeleton class="h-14 w-full rounded-md" />
			<Skeleton class="h-10 w-full rounded-md" />
			<Skeleton class="h-64 w-full rounded-md" />
		</div>
	{:else if sessionDetailsQuery.error}
		<div class="flex flex-1 flex-col items-center justify-center gap-3 p-6 text-center">
			<p class="text-xs font-semibold text-destructive">{m.common_load_error()}</p>
			<Button
				variant="outline"
				size="sm"
				onclick={() => sessionDetailsQuery.refetch()}
			>
				{m.common_retry()}
			</Button>
		</div>
	{:else}
		<!-- Fixed Header & Tabs -->
		<header class="shrink-0 border-b border-border bg-background px-6 pt-3.5">
			<div class="flex min-w-0 items-center justify-between gap-3 pb-3.5">
				<div class="flex min-w-0 items-center gap-2.5">
					<Button
						href={localizeHref(`/${orgId}/academics/exams/sessions`)}
						variant="ghost"
						size="icon-sm"
						class="shrink-0 text-muted-foreground hover:text-foreground"
						title={m.common_action_back()}
						aria-label={m.common_action_back()}
					>
						<ArrowLeft size={16} class="rtl:rotate-180" />
					</Button>

					<h1 class="truncate text-base font-semibold text-foreground">
						{session?.name_ar || session?.name || `Session ${sessionId}`}
					</h1>
					<ExamStatusBadge status={session?.status || "draft"} />
				</div>

				<div class="flex shrink-0 items-center gap-2">
					<SplitActionMenu
						label={primaryHeaderAction.label}
						menuLabel={m.operations_ui_actions()}
						actions={headerActions}
						onprimary={primaryHeaderAction.onSelect}
						variant="outline"
						disabled={primaryHeaderAction.disabled}
					/>
				</div>
			</div>

			<nav class="-mb-px flex min-w-0 items-center gap-1 overflow-x-auto scrollbar-hide">
				{#each tabs as tab (tab.id)}
					<button
						type="button"
						class="flex shrink-0 cursor-pointer items-center gap-2 border-b-2 px-3 py-2.5 text-xs font-medium whitespace-nowrap transition-colors
							{activeTab === tab.id
								? 'border-primary font-semibold text-foreground'
								: 'border-transparent text-muted-foreground hover:text-foreground'}"
						onclick={() => (activeTab = tab.id)}
					>
						<span>{tab.label}</span>
						{#if tab.count > 0}
							<span class="rounded bg-muted px-1.5 py-0.5 font-mono text-[11px] text-muted-foreground">
								{tab.count}
							</span>
						{/if}
					</button>
				{/each}
			</nav>
		</header>

		<!-- Scrollable Tab Content -->
		<div class="min-h-0 min-w-0 flex-1 overflow-y-auto px-6 py-5">
			<!-- ═══ Subjects Tab ═══ -->
			{#if activeTab === "subjects"}
				<div class="flex flex-col gap-3">
					<div class="flex justify-end">
						<Button variant="outline" size="sm" disabled={!canSchedule} onclick={() => (isBulkSubjectSheetOpen = true)}>
							{getLocale() === "ar" ? "إضافة المواد جماعيًا" : "Add subjects in bulk"}
						</Button>
					</div>
					{#if subjects.length === 0}
						<div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border py-12 text-center">
							<p class="text-xs text-muted-foreground">{m.academics_exams_no_subjects()}</p>
							<Button variant="outline" size="sm" disabled={!canSchedule} onclick={() => (isSubjectSheetOpen = true)}>
								{m.common_exams_subjects_add()}
							</Button>
						</div>
					{:else}
						<div class="h-[min(68dvh,48rem)] min-h-64 w-full min-w-0">
							<OrbisGrid
								columns={subjectColumns}
								source={subjectGridSource}
								clientQuery
								readonly
								rtl={getLocale() === "ar"}
								emptyTitle={m.academics_exams_no_subjects()}
							/>
						</div>
					{/if}
				</div>

			<!-- ═══ Schedule Tab ═══ -->
			{:else if activeTab === "schedule"}
				<div class="flex flex-col gap-3">
					{#if activeSchedules.length === 0}
						<div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border py-12 text-center">
							<p class="text-xs text-muted-foreground">{m.academics_exams_no_exams_scheduled()}</p>
							<Button variant="outline" size="sm" disabled={!canSchedule} onclick={() => (isSubjectSheetOpen = true)}>
								{m.common_exams_subjects_add()}
							</Button>
						</div>
					{:else}
						<div class="h-[min(68dvh,48rem)] min-h-64 w-full min-w-0">
							<OrbisGrid
								columns={scheduleColumns}
								source={scheduleGridSource}
								rowIdKey="id"
								clientQuery
								headerSort
								readonly
								rtl={getLocale() === "ar"}
								onaction={handleScheduleGridAction}
								emptyTitle={m.academics_exams_no_exams_scheduled()}
							/>
						</div>
					{/if}
				</div>

			<!-- ═══ Seating Tab ═══ -->
			{:else if activeTab === "seating"}
				<div class="flex flex-col gap-3">
					<div class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-border bg-card px-4 py-3">
						<div class="flex flex-col gap-1">
							<h2 class="text-sm font-semibold text-foreground">{getLocale() === "ar" ? "مرشحو الدورة" : "Session candidates"}</h2>
							<p class="text-xs text-muted-foreground">
								{getLocale() === "ar"
									? `${candidateStudents.length} بقيد نشط · ${seatingNumbers.length} رقم جلوس صادر · ${pendingCandidates.length} بانتظار الإصدار`
									: `${candidateStudents.length} active candidates · ${seatingNumbers.length} seating numbers issued · ${pendingCandidates.length} pending`}
							</p>
							{#if pendingEnrollmentCount > 0}
								<div class="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
									<span>{getLocale() === "ar" ? `${pendingEnrollmentCount} قيد بانتظار الاعتماد؛ لا تصدر له أرقام بعد.` : `${pendingEnrollmentCount} enrollments await approval and cannot receive numbers yet.`}</span>
									<a
										href={localizeHref(`/${orgId}/students?enrollmentStatus=pending_approval`)}
										class="font-medium text-primary hover:underline"
									>
										{getLocale() === "ar" ? "عرض الطلاب" : "View students"}
									</a>
									<span>·</span>
									<a
										href={localizeHref(`/${orgId}/approvals`)}
										class="font-medium text-primary hover:underline"
									>
										{getLocale() === "ar" ? "مراجعة الاعتمادات" : "Review approvals"}
									</a>
								</div>
							{/if}
						</div>
						<Button variant="default" size="sm" disabled={!canGenerateSeating || !pendingCandidates.length} onclick={handleGenerateSeating}>
							{m.common_exams_actions_generate_seating()}
						</Button>
					</div>
					{#if pendingCandidates.length > 0}
						<div class="flex flex-col gap-2">
							<h3 class="text-xs font-semibold text-foreground">{getLocale() === "ar" ? "طلاب بانتظار رقم الجلوس" : "Students awaiting seating numbers"}</h3>
							<div class="h-[min(45dvh,30rem)] min-h-52 w-full min-w-0">
								<OrbisGrid columns={candidateColumns} source={candidateGridSource} clientQuery readonly rowIdKey="id" rtl={getLocale() === "ar"} />
							</div>
						</div>
					{:else if seatingNumbers.length === 0}
						<div class="rounded-md border border-dashed border-border px-6 py-10 text-center text-xs text-muted-foreground">
							{#if schedules.length === 0}
								{getLocale() === "ar" ? "لا توجد اختبارات مواد مجدولة في هذه الدورة. أضف مادة وشعبة وحدد موعد الاختبار أولًا." : "No subject exams are scheduled in this session. Add a subject and section, then schedule its exam first."}
							{:else if enrollments.length > 0}
								{getLocale() === "ar" ? "توجد قيود نشطة، لكن بيانات الطلاب المرتبطة بها لم تُحمّل. راجع ربط الطلاب بالشعب في هذه الفترة." : "Active enrollments exist, but their student records were not loaded. Check the students' section assignments for this period."}
							{:else if pendingEnrollmentCount > 0}
								<div class="flex flex-col items-center gap-2">
									<span>{getLocale() === "ar" ? "طلاب الشعبة مسجلون لكن قيودهم بانتظار الاعتماد. اعتمد القيود أولًا لإصدار الأرقام." : "Students are registered in this section, but their enrollments await approval. Approve them before issuing numbers."}</span>
									<div class="flex items-center gap-2">
										<Button href={localizeHref(`/${orgId}/students?enrollmentStatus=pending_approval`)} variant="outline" size="sm">
											{getLocale() === "ar" ? "عرض الطلاب" : "View students"}
										</Button>
										<Button href={localizeHref(`/${orgId}/approvals`)} variant="default" size="sm">
											{getLocale() === "ar" ? "مراجعة الاعتمادات" : "Review approvals"}
										</Button>
									</div>
								</div>
							{:else}
								{getLocale() === "ar" ? "لا توجد قيود نشطة لطلاب الشعب المجدولة في سلسلة فترة هذه الدورة. راجع العام والفصل والشعب والقيود؛ القيد بلا شعبة لا يدخل في التوليد التلقائي." : "No active enrollments were found for the scheduled sections in this period hierarchy. Check the year, term, sections, and enrollments; sectionless enrollments are not included automatically."}
							{/if}
						</div>
					{/if}
					{#if seatingNumbers.length > 0}
						<h3 class="text-xs font-semibold text-foreground">{getLocale() === "ar" ? "أرقام الجلوس الصادرة" : "Issued seating numbers"}</h3>
						<div class="h-[min(68dvh,48rem)] min-h-64 w-full min-w-0">
							<OrbisGrid
								columns={seatingColumns}
								source={seatingGridSource}
								clientQuery
								readonly
								rowIdKey="id"
								rtl={getLocale() === "ar"}
								onselection={handleSeatingSelection}
								onaction={handleSeatingGridAction}
								emptyTitle={m.academics_exams_no_seating_numbers()}
							/>
						</div>
					{/if}
				</div>

			<!-- ═══ Secret Grading Tab ═══ -->
			{:else if activeTab === "secret_grading"}
				<SecretGradeFileImport
					{schedules}
					{sectionSubjects}
					subjects={schoolSubjects}
					canWrite={canWriteGrades}
					canApprove={canApproveGrades}
					onCommitted={() => queryClient.invalidateQueries({ queryKey: queryKeys.exam.details(orgId, sessionId) })}
				/>

			<!-- ═══ Secret Numbers Tab ═══ -->
			{:else if activeTab === "secrets"}
				{#if secretNumbers.length === 0}
					<div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border py-12 text-center">
						<p class="text-xs text-muted-foreground">{m.operations_ui_secret_numbers_empty()}</p>
					</div>
				{:else}
					<div class="h-[min(68dvh,48rem)] min-h-64 w-full min-w-0">
						<OrbisGrid
							columns={secretColumns}
							source={secretGridSource}
							clientQuery
							readonly
							rowIdKey="id"
							rtl={getLocale() === "ar"}
							emptyTitle={m.operations_ui_secret_numbers()}
						/>
					</div>
				{/if}

			<!-- ═══ Halls Tab ═══ -->
			{:else if activeTab === "halls"}
				<div class="flex flex-col gap-3">
					{#if rooms.length === 0}
						<div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border py-12 text-center">
							<p class="text-xs text-muted-foreground">{m.academics_exams_no_classrooms()}</p>
						</div>
					{:else}
						<div class="grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
							{#each rooms as room (room.id)}
								{@const activeHall = hallByRoomId.get(String(room.id))}
								{@const isAct = !!activeHall}
								<Card class="flex flex-col gap-3 rounded-md border-border bg-card p-4 transition-colors {isAct ? 'border-primary/50' : 'hover:border-primary/30'}">
									<div class="flex items-center justify-between gap-2">
										<span class="truncate text-sm font-medium text-foreground">{room.name_ar || room.name}</span>
										<span class="shrink-0 rounded border px-2 py-0.5 text-[11px] font-medium {isAct ? 'border-success/25 bg-success/10 text-success' : 'border-border bg-muted text-muted-foreground'}">
											{isAct ? m.operations_ui_active_committee() : m.operations_ui_inactive()}
										</span>
									</div>

									{#if isAct}
										{@const utilPct = activeHall.capacity > 0 ? Math.min(100, Math.round((activeHall.allocated_count / activeHall.capacity) * 100)) : 0}
										<div class="flex flex-col gap-2">
											<div class="flex justify-between font-mono text-xs text-muted-foreground">
												<span>{m.academics_exams_allocated_capacity()}{activeHall.capacity}</span>
												<span>{m.academics_exams_allocated()}{activeHall.allocated_count}{m.academics_exams_student_suffix()}</span>
											</div>
											<div class="h-1.5 w-full overflow-hidden rounded-full bg-muted">
												<div
													class="h-full rounded-full transition-all duration-300 {utilPct > 90 ? 'bg-destructive' : utilPct > 70 ? 'bg-warning' : 'bg-success'}"
													style="width: {utilPct}%"
												></div>
											</div>
											<Button
												variant="ghost"
												size="sm"
												disabled={!canManageRooms}
												class="self-end text-muted-foreground hover:text-destructive"
												onclick={() => handleToggleHall(room)}
											>
												{m.operations_ui_deactivate_exam_committee()}
											</Button>
										</div>
									{:else}
										<div class="flex items-center justify-between pt-1">
											<span class="text-xs text-muted-foreground">{m.academics_exams_default_capacity()}{room.capacity || 30}</span>
											<Button
												variant="ghost"
												size="sm"
												disabled={!canManageRooms}
												class="text-primary hover:bg-primary/5"
												onclick={() => handleToggleHall(room)}
											>
												{m.operations_ui_activate_as_committee()}
											</Button>
										</div>
									{/if}
								</Card>
							{/each}
						</div>
					{/if}
				</div>

			<!-- ═══ Proctors Tab ═══ -->
			{:else if activeTab === "proctors"}
				<div class="flex flex-col gap-3">
					{#if proctors.length === 0}
						<div class="flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border py-12 text-center">
							<p class="text-xs text-muted-foreground">{m.academics_exams_no_proctors_assigned()}</p>
							<Button
								variant="outline"
								size="sm"
								disabled={!canAssignProctors || !schedules.length}
								onclick={() => (isProctorAssignSheetOpen = true)}
							>
								{m.common_exams_actions_assign_proctors()}
							</Button>
						</div>
					{:else}
						<div class="h-[min(68dvh,48rem)] min-h-64 w-full min-w-0">
							<OrbisGrid
								columns={proctorColumns}
								source={proctorGridSource}
								clientQuery
								readonly
								rowIdKey="id"
								rtl={getLocale() === "ar"}
								onaction={(event) => {
									if (event.actionId === "delete") {
										handleDeleteProctor(String(event.row.id));
									}
								}}
								emptyTitle={m.academics_exams_no_proctors_assigned()}
							/>
						</div>
					{/if}
				</div>
			{/if}
		</div>
	{/if}
</div>

<ExamProctorAssignSheet
	bind:open={isProctorAssignSheetOpen}
	{orgId}
	{schedules}
	onSuccess={loadSession}
/>

<SubjectAddSheet
	bind:open={isSubjectSheetOpen}
	{orgId}
	{sessionId}
	periodId={session?.period_id || ""}
	examStartDate={session?.start_date || ""}
	examEndDate={session?.end_date || ""}
	onSuccess={loadSession}
/>

<BulkSubjectAddSheet
	bind:open={isBulkSubjectSheetOpen}
	{orgId}
	{sessionId}
	periodId={session?.period_id || ""}
	examStartDate={session?.start_date || ""}
	examEndDate={session?.end_date || ""}
	onSuccess={loadSession}
/>

<SessionCreateSheet
	bind:open={isEditSheetOpen}
	{orgId}
	{session}
	onSuccess={loadSession}
/>

<PrintDialog
	bind:open={printDialogOpen}
	entityType="exam"
	documentType="EXAM_CARD"
	entityIds={Array.from(selectedSeatIds)}
	entityLabels={selectedSeatingLabels}
	contexts={selectedSeatingContexts}
/>

{#snippet seatingSelectionActions()}
	<Button
		type="button"
		variant="ghost"
		size="sm"
		class="h-8 px-2.5 text-xs font-medium text-muted-foreground hover:text-foreground"
		onclick={() => (selectedSeatIds = new Set())}
	>
		{m.operations_ui_clear_selection()}
	</Button>
	<Button
		type="button"
		variant="outline"
		size="sm"
		class="h-8 px-3 text-xs font-semibold"
		onclick={() => (printDialogOpen = true)}
	>
		{m.common_print_templates()}
	</Button>
	{#if canDeleteIssuedNumbers}
		<Button
			type="button"
			variant="destructive"
			size="sm"
			class="h-8 px-3 text-xs font-semibold"
			onclick={handleDeleteSelectedSeating}
		>
			{m.operations_ui_seating_bulk_delete_label()}
		</Button>
	{/if}
{/snippet}

<SettingsBottomBar
	visible={selectedSeatIds.size > 0}
	isDirty={selectedSeatIds.size > 0}
	message={m.operations_ui_seating_selection_count({
		selected: selectedSeatIds.size,
		total: seatingNumbers.length,
	})}
	statusVariant="primary"
	actions={seatingSelectionActions}
/>
