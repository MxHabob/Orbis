<script lang="ts">
import { page } from "$app/state";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { formatNumber } from "#lib/core/i18n";
import {
  AcademicCap,
  ArchiveBox,
  BookOpen,
  ChartBar,
  CheckCircle,
  ClipboardCheck,
  Plus,
  Refresh,
  Trash,
} from "@orbis/icons";
import {
  OrbisGrid,
  type ActionItem,
  type DataQuery,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { toast } from "@orbis/ui";
import { api } from "#lib/api";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Dialog, DialogContent } from "@orbis/ui/dialog";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@orbis/ui/tabs";
import DiscussionForm from "#lib/features/learning/components/discussion-form.svelte";
import LessonCreateSheet from "#lib/features/learning/components/lesson-create-sheet.svelte";
import ModuleForm from "#lib/features/learning/components/module-form.svelte";
import {
  createLearningAssignmentsQuery,
  createLearningCourseAnalyticsQuery,
  createLearningCourseTreeQuery,
  createLearningDiscussionsQuery,
  createLearningMutations,
  createLearningQuestionBanksQuery,
  createLearningQuestionsQuery,
  createLearningQuizzesQuery,
  localizedTitle,
} from "#lib/features/learning/queries";
import SettingsBottomBar from "#lib/shared/components/settings-bottom-bar.svelte";
import { confirmStore, effectiveContext } from "#lib/stores";

const orgId = $derived(page.params.orgId || "");
const courseId = $derived(page.params.courseId || "");
const canManageCourses = $derived(
  !effectiveContext.permissionsLoaded ||
    effectiveContext.hasPermission("lms:course:write"),
);

const treeQuery = createLearningCourseTreeQuery(() => courseId);
const analyticsQuery = createLearningCourseAnalyticsQuery(() => courseId);
const discussionsQuery = createLearningDiscussionsQuery(() => courseId);
const assignmentsQuery = createLearningAssignmentsQuery(() => courseId);
const quizzesQuery = createLearningQuizzesQuery(() => courseId);

const {
  syncCourseGrades,
  updateCourse,
  updateModule,
  deleteModule,
  updateLesson,
  deleteLesson,
  createAssignment,
  updateAssignment,
  deleteAssignment,
  createQuiz,
  deleteQuiz,
  attachQuizQuestion,
  createDiscussionPost,
} = createLearningMutations();

const tree = $derived(treeQuery.data ?? null);
const analytics = $derived(analyticsQuery.data ?? null);
const discussions = $derived(discussionsQuery.data ?? []);
const assignments = $derived(assignmentsQuery.data ?? []);
const quizzes = $derived(quizzesQuery.data ?? []);

let activeTab = $state("curriculum");
let moduleDialogOpen = $state(false);
let lessonSheetOpen = $state(false);
let targetModuleId = $state("");
let discussionDialogOpen = $state(false);
let discussionSearch = $state("");

// Curriculum grid state
let curriculumSearch = $state("");
let selectedCurriculumKeys = $state<Set<string>>(new Set());

// Assignments state
let assignmentDialogOpen = $state(false);
let assignmentTitle = $state("");
let assignmentTitleAr = $state("");
let assignmentMaxScore = $state("100");
let assignmentSearch = $state("");
let selectedAssignmentIds = $state<Set<string>>(new Set());

// Quizzes state
let quizDialogOpen = $state(false);
let quizTitle = $state("");
let quizTitleAr = $state("");
let quizMaxAttempts = $state("1");
let quizSearch = $state("");
let selectedQuizIds = $state<Set<string>>(new Set());

let isBulkProcessing = $state(false);

function openAddLesson(moduleId: string) {
  targetModuleId = moduleId;
  lessonSheetOpen = true;
}

async function handleSyncGrades() {
  if (!courseId || syncCourseGrades.isPending) return;
  try {
    const res = await syncCourseGrades.mutateAsync(courseId);
    toast.success(
      m.learning_grades_synced({ count: String(res.synced_students) }),
    );
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

async function handleCourseStatus(status: "draft" | "published" | "archived") {
  if (!courseId) return;
  try {
    await updateCourse.mutateAsync({ courseId, data: { status } });
    toast.success(m.learning_saved_success());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

// Curriculum Grid (modules + lessons)
interface CurriculumRow {
  [key: string]: unknown;
  id: string;
  entity_id: string;
  module_id: string;
  kind: "module" | "lesson";
  __idx: number;
  __selected: boolean;
  module_title: string;
  lesson_title: string;
  lesson_type: string;
  is_published: boolean;
  status_display: string;
}

const curriculumRows = $derived.by<CurriculumRow[]>(() => {
  if (!tree) return [];
  const q = curriculumSearch.trim().toLowerCase();
  const rows: CurriculumRow[] = [];
  let idx = 1;
  for (const mod of tree.modules) {
    const modTitle = localizedTitle(mod.title, mod.title_ar);
    const modRowKey = `module:${mod.id}`;
    rows.push({
      id: modRowKey,
      entity_id: mod.id,
      module_id: mod.id,
      kind: "module",
      __idx: idx++,
      __selected: selectedCurriculumKeys.has(modRowKey),
      module_title: modTitle,
      lesson_title: "—",
      lesson_type: m.learning_module_label(),
      is_published: mod.is_published,
      status_display: mod.is_published ? "published" : "draft",
    });
    for (const lesson of mod.lessons) {
      const lessonTitle = localizedTitle(lesson.title, lesson.title_ar);
      const lessonRowKey = `lesson:${lesson.id}`;
      rows.push({
        id: lessonRowKey,
        entity_id: lesson.id,
        module_id: mod.id,
        kind: "lesson",
        __idx: idx++,
        __selected: selectedCurriculumKeys.has(lessonRowKey),
        module_title: modTitle,
        lesson_title: lessonTitle,
        lesson_type: lesson.lesson_type,
        is_published: lesson.is_published,
        status_display: lesson.is_published ? "published" : "draft",
      });
    }
  }
  if (!q) return rows;
  return rows.filter(
    (r) =>
      r.module_title.toLowerCase().includes(q) ||
      r.lesson_title.toLowerCase().includes(q) ||
      r.lesson_type.toLowerCase().includes(q),
  );
});

const curriculumActions = $derived.by<ActionItem[]>(() =>
  canManageCourses
    ? [
        {
          id: "add_lesson",
          label: m.learning_add_lesson(),
          icon: "Plus",
        },
        {
          id: "publish",
          label: m.learning_publish(),
          icon: "CheckCircle",
        },
        {
          id: "unpublish",
          label: m.learning_unpublish(),
          icon: "ArchiveBox",
        },
        {
          id: "delete",
          label: m.common_action_delete(),
          icon: "Trash",
          variant: "destructive",
        },
      ]
    : [],
);

const curriculumColumns = $derived.by<OrbisColumnDef[]>(() => {
  const cols: OrbisColumnDef[] = [];
  if (canManageCourses) {
    cols.push({
      id: "__selected",
      prop: "__selected",
      header: "",
      name: "",
      width: 44,
      size: 44,
      type: "boolean",
      align: "center",
      sort: false,
      pin: "left",
    });
  }
  cols.push(
    {
      id: "__idx",
      prop: "__idx",
      header: "#",
      name: "#",
      width: 48,
      size: 48,
      align: "center",
      readonly: true,
      pin: "left",
    },
    {
      id: "module_title",
      prop: "module_title",
      header: m.learning_module_label(),
      name: "Module",
      width: 210,
      size: 210,
      readonly: true,
      pin: "left",
      cellClass: "font-medium",
    },
    {
      id: "lesson_title",
      prop: "lesson_title",
      header: m.learning_lesson_label(),
      name: "Lesson",
      width: 240,
      size: 240,
      readonly: true,
    },
    {
      id: "lesson_type",
      prop: "lesson_type",
      header: m.learning_lesson_type_label(),
      name: "Type",
      width: 130,
      size: 130,
      type: "badge",
      align: "center",
      readonly: true,
    },
    {
      id: "status_display",
      prop: "status_display",
      header: m.common_status(),
      name: "Status",
      width: 120,
      size: 120,
      type: "badge",
      align: "center",
      readonly: true,
    },
  );
  if (canManageCourses) {
    cols.push({
      id: "actions",
      prop: "actions",
      header: m.ui_copy_actions_c48127a5(),
      name: "Actions",
      width: 120,
      size: 120,
      type: "action",
      align: "center",
      readonly: true,
      meta: { items: curriculumActions },
    });
  }
  return cols;
});

async function handleCurriculumAction(event: GridActionEvent) {
  const row = event.row as unknown as CurriculumRow | undefined;
  if (!row?.id) return;

  if (event.actionId === "toggle-select" || event.actionId === "select") {
    const next = new Set(selectedCurriculumKeys);
    if (event.selected ?? !next.has(row.id)) next.add(row.id);
    else next.delete(row.id);
    selectedCurriculumKeys = next;
  } else if (event.actionId === "select-all") {
    const next = new Set(selectedCurriculumKeys);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) next.add(id);
      else next.delete(id);
    }
    selectedCurriculumKeys = next;
  } else if (event.actionId === "add_lesson") {
    openAddLesson(row.module_id);
  } else if (event.actionId === "publish" || event.actionId === "unpublish") {
    const isPublished = event.actionId === "publish";
    if (row.kind === "module") {
      await updateModule.mutateAsync({
        courseId,
        moduleId: row.entity_id,
        data: { is_published: isPublished },
      });
    } else {
      await updateLesson.mutateAsync({
        courseId,
        lessonId: row.entity_id,
        data: { is_published: isPublished },
      });
    }
    toast.success(m.learning_saved_success());
  } else if (event.actionId === "attach_question") {
    attachQuizId = row.id;
    attachDialogOpen = true;
  } else if (event.actionId === "delete") {
    const label = row.kind === "module" ? row.module_title : row.lesson_title;
    const confirmed = await confirmStore.prompt({
      title: m.common_action_delete(),
      description: label,
      confirmText: m.common_action_delete(),
      cancelText: m.common_action_cancel(),
      variant: "destructive",
    });
    if (!confirmed) return;
    if (row.kind === "module") {
      await deleteModule.mutateAsync({ courseId, moduleId: row.entity_id });
    } else {
      await deleteLesson.mutateAsync({ courseId, lessonId: row.entity_id });
    }
    const next = new Set(selectedCurriculumKeys);
    next.delete(row.id);
    selectedCurriculumKeys = next;
    toast.success(m.learning_saved_success());
  }
}

// Assignments Grid
const assignmentRows = $derived.by(() => {
  const q = assignmentSearch.trim().toLowerCase();
  const mapped = assignments.map((a, i) => ({
    ...a,
    __idx: i + 1,
    __selected: selectedAssignmentIds.has(a.id),
    title_display: localizedTitle(a.title, a.title_ar),
    status_display: a.is_published ? "published" : "draft",
  }));
  if (!q) return mapped;
  return mapped.filter((a) => a.title_display.toLowerCase().includes(q));
});

const assignmentActions = $derived.by<ActionItem[]>(() =>
  canManageCourses
    ? [
        {
          id: "publish",
          label: m.learning_publish(),
          icon: "CheckCircle",
        },
        {
          id: "unpublish",
          label: m.learning_unpublish(),
          icon: "ArchiveBox",
        },
        {
          id: "delete",
          label: m.common_action_delete(),
          icon: "Trash",
          variant: "destructive",
        },
      ]
    : [],
);

const assignmentColumns = $derived.by<OrbisColumnDef[]>(() => {
  const cols: OrbisColumnDef[] = [];
  if (canManageCourses) {
    cols.push({
      id: "__selected",
      prop: "__selected",
      header: "",
      name: "",
      width: 44,
      size: 44,
      type: "boolean",
      align: "center",
      sort: false,
      pin: "left",
    });
  }
  cols.push(
    {
      id: "__idx",
      prop: "__idx",
      header: "#",
      name: "#",
      width: 48,
      size: 48,
      align: "center",
      readonly: true,
      pin: "left",
    },
    {
      id: "title_display",
      prop: "title_display",
      header: m.learning_assignments_title(),
      name: "Title",
      width: 260,
      size: 260,
      readonly: true,
      cellClass: "font-medium",
    },
    {
      id: "max_score",
      prop: "max_score",
      header: "Max Score",
      name: "Max Score",
      width: 110,
      size: 110,
      align: "center",
      readonly: true,
      cellClass: "font-mono",
    },
    {
      id: "status_display",
      prop: "status_display",
      header: m.common_status(),
      name: "Status",
      width: 120,
      size: 120,
      type: "badge",
      align: "center",
      readonly: true,
    },
  );
  if (canManageCourses) {
    cols.push({
      id: "actions",
      prop: "actions",
      header: m.ui_copy_actions_c48127a5(),
      name: "Actions",
      width: 110,
      size: 110,
      type: "action",
      align: "center",
      readonly: true,
      meta: { items: assignmentActions },
    });
  }
  return cols;
});

async function handleCreateAssignment(e: SubmitEvent) {
  e.preventDefault();
  if (!assignmentTitle.trim()) return;
  try {
    await createAssignment.mutateAsync({
      courseId,
      title: assignmentTitle.trim(),
      title_ar: assignmentTitleAr.trim() || undefined,
      max_score: assignmentMaxScore.trim() || "100",
      is_published: true,
    });
    assignmentTitle = "";
    assignmentTitleAr = "";
    assignmentMaxScore = "100";
    assignmentDialogOpen = false;
    toast.success(m.learning_saved_success());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

async function handleAssignmentAction(event: GridActionEvent) {
  const row = event.row as { id?: string; title_display?: string } | undefined;
  if (!row?.id) return;

  if (event.actionId === "toggle-select" || event.actionId === "select") {
    const next = new Set(selectedAssignmentIds);
    if (event.selected ?? !next.has(row.id)) next.add(row.id);
    else next.delete(row.id);
    selectedAssignmentIds = next;
  } else if (event.actionId === "select-all") {
    const next = new Set(selectedAssignmentIds);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) next.add(id);
      else next.delete(id);
    }
    selectedAssignmentIds = next;
  } else if (event.actionId === "publish" || event.actionId === "unpublish") {
    await updateAssignment.mutateAsync({
      courseId,
      assignmentId: row.id,
      data: { is_published: event.actionId === "publish" },
    });
    toast.success(m.learning_saved_success());
  } else if (event.actionId === "attach_question") {
    attachQuizId = row.id;
    attachDialogOpen = true;
  } else if (event.actionId === "delete") {
    const ok = await confirmStore.prompt({
      title: m.common_action_delete(),
      description: row.title_display ?? "",
      confirmText: m.common_action_delete(),
      cancelText: m.common_action_cancel(),
      variant: "destructive",
    });
    if (!ok) return;
    await deleteAssignment.mutateAsync({ courseId, assignmentId: row.id });
    toast.success(m.learning_saved_success());
  }
}

// Quizzes Grid
const quizRows = $derived.by(() => {
  const q = quizSearch.trim().toLowerCase();
  const mapped = quizzes.map((quiz, i) => ({
    ...quiz,
    __idx: i + 1,
    __selected: selectedQuizIds.has(quiz.id),
  }));
  if (!q) return mapped;
  return mapped.filter((quiz) => quiz.title.toLowerCase().includes(q));
});

const quizActions = $derived.by<ActionItem[]>(() =>
  canManageCourses
    ? [
        {
          id: "attach_question",
          label: m.common_action_add(),
          icon: "Plus",
        },
        {
          id: "delete",
          label: m.common_action_delete(),
          icon: "Trash",
          variant: "destructive",
        },
      ]
    : [],
);

let attachDialogOpen = $state(false);
let attachQuizId = $state("");
let selectedBankId = $state("");
let selectedQuestionId = $state("");
let attachPoints = $state("1");
let isAttachingQuestion = $state(false);

const questionBanksQuery = createLearningQuestionBanksQuery();
const bankQuestionsQuery = createLearningQuestionsQuery(() => selectedBankId);
const questionBanks = $derived(questionBanksQuery.data ?? []);
const bankQuestions = $derived(bankQuestionsQuery.data ?? []);

let replyDialogOpen = $state(false);
let replyThreadId = $state("");
let replyThreadTitle = $state("");
let replyBody = $state("");
let isPostingReply = $state(false);

async function handleAttachQuestion(e: SubmitEvent) {
  e.preventDefault();
  if (!attachQuizId || !selectedQuestionId) return;
  isAttachingQuestion = true;
  try {
    await attachQuizQuestion.mutateAsync({
      courseId,
      quizId: attachQuizId,
      question_id: selectedQuestionId,
      points: attachPoints.trim() || "1",
    });
    toast.success(m.learning_saved_success());
    attachDialogOpen = false;
    selectedQuestionId = "";
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isAttachingQuestion = false;
  }
}

async function handlePostReply(e: SubmitEvent) {
  e.preventDefault();
  if (!replyThreadId || !replyBody.trim()) return;
  isPostingReply = true;
  try {
    await createDiscussionPost.mutateAsync({
      courseId,
      threadId: replyThreadId,
      body: replyBody.trim(),
    });
    toast.success(m.learning_saved_success());
    replyBody = "";
    replyDialogOpen = false;
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isPostingReply = false;
  }
}

const quizColumns = $derived.by<OrbisColumnDef[]>(() => {
  const cols: OrbisColumnDef[] = [];
  if (canManageCourses) {
    cols.push({
      id: "__selected",
      prop: "__selected",
      header: "",
      name: "",
      width: 44,
      size: 44,
      type: "boolean",
      align: "center",
      sort: false,
      pin: "left",
    });
  }
  cols.push(
    {
      id: "__idx",
      prop: "__idx",
      header: "#",
      name: "#",
      width: 48,
      size: 48,
      align: "center",
      readonly: true,
      pin: "left",
    },
    {
      id: "title",
      prop: "title",
      header: m.learning_quizzes_title(),
      name: "Quiz",
      width: 300,
      size: 300,
      readonly: true,
      cellClass: "font-medium",
    },
    {
      id: "max_attempts",
      prop: "max_attempts",
      header: "Attempts",
      name: "Attempts",
      width: 110,
      size: 110,
      align: "center",
      readonly: true,
      cellClass: "font-mono",
    },
  );
  if (canManageCourses) {
    cols.push({
      id: "actions",
      prop: "actions",
      header: m.ui_copy_actions_c48127a5(),
      name: "Actions",
      width: 110,
      size: 110,
      type: "action",
      align: "center",
      readonly: true,
      meta: { items: quizActions },
    });
  }
  return cols;
});

async function handleCreateQuiz(e: SubmitEvent) {
  e.preventDefault();
  if (!quizTitle.trim()) return;
  try {
    await createQuiz.mutateAsync({
      courseId,
      title: quizTitle.trim(),
      title_ar: quizTitleAr.trim() || undefined,
      max_attempts: Number(quizMaxAttempts) || 1,
    });
    quizTitle = "";
    quizTitleAr = "";
    quizMaxAttempts = "1";
    quizDialogOpen = false;
    toast.success(m.learning_saved_success());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

async function handleQuizAction(event: GridActionEvent) {
  const row = event.row as { id?: string; title?: string } | undefined;
  if (!row?.id) return;

  if (event.actionId === "toggle-select" || event.actionId === "select") {
    const next = new Set(selectedQuizIds);
    if (event.selected ?? !next.has(row.id)) next.add(row.id);
    else next.delete(row.id);
    selectedQuizIds = next;
  } else if (event.actionId === "select-all") {
    const next = new Set(selectedQuizIds);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) next.add(id);
      else next.delete(id);
    }
    selectedQuizIds = next;
  } else if (event.actionId === "attach_question") {
    attachQuizId = row.id;
    attachDialogOpen = true;
  } else if (event.actionId === "delete") {
    const ok = await confirmStore.prompt({
      title: m.common_action_delete(),
      description: row.title ?? "",
      confirmText: m.common_action_delete(),
      cancelText: m.common_action_cancel(),
      variant: "destructive",
    });
    if (!ok) return;
    await deleteQuiz.mutateAsync({ courseId, quizId: row.id });
    toast.success(m.learning_saved_success());
  }
}

// Discussions Grid
const discussionRows = $derived.by(() => {
  const q = discussionSearch.trim().toLowerCase();
  const mapped = discussions.map((thread, i) => ({
    ...thread,
    __idx: i + 1,
    pinned_display: thread.is_pinned ? m.learning_pinned() : "—",
  }));
  if (!q) return mapped;
  return mapped.filter((t) => t.title.toLowerCase().includes(q));
});

const discussionColumns = $derived.by<OrbisColumnDef[]>(() => [
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    align: "center",
    readonly: true,
    pin: "left",
  },
  {
    id: "title",
    prop: "title",
    header: m.learning_discussions_title(),
    name: "Topic",
    width: 320,
    size: 320,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "pinned_display",
    prop: "pinned_display",
    header: m.common_status(),
    name: "Status",
    width: 130,
    size: 130,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "actions",
    prop: "actions",
    header: m.ui_copy_actions_c48127a5(),
    name: "Actions",
    width: 110,
    size: 110,
    type: "action",
    align: "center",
    readonly: true,
    meta: {
      items: [
        {
          id: "reply",
          label: m.learning_post_topic(),
          icon: "Plus",
        },
      ],
    },
  },
]);

function handleDiscussionAction(event: GridActionEvent) {
  const row = event.row as { id?: string; title?: string } | undefined;
  if (!row?.id) return;
  if (event.actionId === "reply" || event.actionId === "dblclick") {
    replyThreadId = row.id;
    replyThreadTitle = row.title ?? "";
    replyDialogOpen = true;
  }
}

async function handleBulkPublishSelected(publish: boolean) {
  isBulkProcessing = true;
  try {
    if (activeTab === "curriculum" && selectedCurriculumKeys.size > 0) {
      for (const key of selectedCurriculumKeys) {
        const [kind, id] = key.split(":");
        if (kind === "module" && id) {
          await updateModule.mutateAsync({
            courseId,
            moduleId: id,
            data: { is_published: publish },
          });
        } else if (kind === "lesson" && id) {
          await updateLesson.mutateAsync({
            courseId,
            lessonId: id,
            data: { is_published: publish },
          });
        }
      }
      selectedCurriculumKeys = new Set();
    } else if (activeTab === "assignments" && selectedAssignmentIds.size > 0) {
      for (const assignmentId of selectedAssignmentIds) {
        await updateAssignment.mutateAsync({
          courseId,
          assignmentId,
          data: { is_published: publish },
        });
      }
      selectedAssignmentIds = new Set();
    }
    toast.success(m.learning_saved_success());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isBulkProcessing = false;
  }
}

async function handleBulkDeleteSelected() {
  const count = activeBulkCount;
  if (count === 0) return;
  const confirmed = await confirmStore.prompt({
    title: m.common_action_delete(),
    description: formatNumber(count),
    confirmText: m.common_action_delete(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
  });
  if (!confirmed) return;

  isBulkProcessing = true;
  try {
    if (activeTab === "curriculum" && selectedCurriculumKeys.size > 0) {
      for (const key of selectedCurriculumKeys) {
        const [kind, id] = key.split(":");
        if (kind === "lesson" && id) {
          await deleteLesson.mutateAsync({ courseId, lessonId: id });
        }
      }
      for (const key of selectedCurriculumKeys) {
        const [kind, id] = key.split(":");
        if (kind === "module" && id) {
          await deleteModule.mutateAsync({ courseId, moduleId: id });
        }
      }
      selectedCurriculumKeys = new Set();
    } else if (activeTab === "assignments" && selectedAssignmentIds.size > 0) {
      for (const assignmentId of selectedAssignmentIds) {
        await deleteAssignment.mutateAsync({ courseId, assignmentId });
      }
      selectedAssignmentIds = new Set();
    } else if (activeTab === "quizzes" && selectedQuizIds.size > 0) {
      for (const quizId of selectedQuizIds) {
        await deleteQuiz.mutateAsync({ courseId, quizId });
      }
      selectedQuizIds = new Set();
    }
    toast.success(m.learning_saved_success());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isBulkProcessing = false;
  }
}

const activeBulkCount = $derived(
  activeTab === "curriculum"
    ? selectedCurriculumKeys.size
    : activeTab === "assignments"
      ? selectedAssignmentIds.size
      : activeTab === "quizzes"
        ? selectedQuizIds.size
        : 0,
);
</script>

<svelte:head>
  <title>{tree?.course.title ?? m.learning_courses_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="relative flex h-full flex-col overflow-hidden bg-background">
  <div class="flex min-h-0 flex-1 flex-col gap-4 p-4">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex items-center gap-2">
        <a
          href={`/${orgId}/learning`}
          class="text-xs text-muted-foreground hover:underline"
        >
          {m.learning_nav_courses()}
        </a>
        <span class="text-xs text-muted-foreground">/</span>
        <h1 class="text-lg font-semibold">
          {tree
            ? localizedTitle(tree.course.title, tree.course.title_ar)
            : m.learning_title()}
        </h1>
        {#if tree}
          <Badge variant="secondary">{tree.course.status}</Badge>
        {/if}
      </div>

      <div class="flex flex-wrap items-center gap-2">
        {#if canManageCourses && tree}
          {#if tree.course.status !== "published"}
            <Button
              size="sm"
              variant="outline"
              onclick={() => void handleCourseStatus("published")}
              disabled={updateCourse.isPending}
            >
              <CheckCircle size={14} />
              {m.learning_publish()}
            </Button>
          {:else}
            <Button
              size="sm"
              variant="outline"
              onclick={() => void handleCourseStatus("archived")}
              disabled={updateCourse.isPending}
            >
              <ArchiveBox size={14} />
              {m.learning_archive()}
            </Button>
          {/if}
        {/if}
        {#if canManageCourses && tree?.course.section_subject_id}
          <Button
            size="sm"
            variant="outline"
            onclick={handleSyncGrades}
            disabled={syncCourseGrades.isPending}
          >
            <Refresh size={14} />
            {m.learning_sync_grades()}
          </Button>
        {/if}
        {#if canManageCourses}
          <Button size="sm" onclick={() => (moduleDialogOpen = true)}>
            <Plus size={14} />
            {m.learning_add_module()}
          </Button>
        {/if}
      </div>
    </div>

    {#if treeQuery.isLoading}
      <div class="rounded-md border border-border bg-card p-6 text-sm text-muted-foreground">
        {m.learning_loading_courses()}
      </div>
    {:else if tree}
      <Tabs bind:value={activeTab} class="flex min-h-0 flex-1 flex-col gap-3">
        <TabsList class="w-fit">
          <TabsTrigger value="curriculum" class="gap-1.5">
            <BookOpen size={14} />
            {m.learning_curriculum_builder()}
          </TabsTrigger>
          <TabsTrigger value="assignments" class="gap-1.5">
            <ClipboardCheck size={14} />
            {m.learning_assignments_title()}
            <Badge variant="secondary" class="ms-1 px-1.5 py-0 text-[10px]">
              {assignments.length}
            </Badge>
          </TabsTrigger>
          <TabsTrigger value="quizzes" class="gap-1.5">
            <AcademicCap size={14} />
            {m.learning_quizzes_title()}
            <Badge variant="secondary" class="ms-1 px-1.5 py-0 text-[10px]">
              {quizzes.length}
            </Badge>
          </TabsTrigger>
          <TabsTrigger value="discussions" class="gap-1.5">
            <ClipboardCheck size={14} />
            {m.learning_discussions_title()}
            <Badge variant="secondary" class="ms-1 px-1.5 py-0 text-[10px]">
              {discussions.length}
            </Badge>
          </TabsTrigger>
          <TabsTrigger value="analytics" class="gap-1.5">
            <ChartBar size={14} />
            {m.learning_nav_analytics()}
          </TabsTrigger>
        </TabsList>

        <TabsContent value="curriculum" class="min-h-0 flex-1">
          <OrbisGrid
            columns={curriculumColumns}
            source={curriculumRows}
            selectedRowIds={selectedCurriculumKeys}
            loading={treeQuery.isLoading}
            height="100%"
            rtl={getLocale() === "ar"}
            clientQuery
            search={curriculumSearch}
            onquerychange={(query: DataQuery) =>
              (curriculumSearch = query.search ?? "")}
            readonly
            onaction={handleCurriculumAction}
            emptyTitle={m.learning_no_lessons()}
          >
            {#snippet emptyActions()}
              {#if canManageCourses}
                <Button size="sm" onclick={() => (moduleDialogOpen = true)}>
                  <Plus size={14} />
                  {m.learning_add_module()}
                </Button>
              {/if}
            {/snippet}

            {#snippet toolbarActions()}
              {#if canManageCourses}
                <div class="flex items-center gap-2">
                  {#if tree.modules.length > 0}
                    <Button
                      size="sm"
                      variant="outline"
                      onclick={() => openAddLesson(tree.modules[0].id)}
                    >
                      <Plus size={14} />
                      {m.learning_add_lesson()}
                    </Button>
                  {/if}
                  <Button size="sm" onclick={() => (moduleDialogOpen = true)}>
                    <Plus size={14} />
                    {m.learning_add_module()}
                  </Button>
                </div>
              {/if}
            {/snippet}
          </OrbisGrid>
        </TabsContent>

        <TabsContent value="assignments" class="min-h-0 flex-1">
          <OrbisGrid
            columns={assignmentColumns}
            source={assignmentRows}
            selectedRowIds={selectedAssignmentIds}
            loading={assignmentsQuery.isLoading}
            height="100%"
            rtl={getLocale() === "ar"}
            clientQuery
            search={assignmentSearch}
            onquerychange={(query: DataQuery) =>
              (assignmentSearch = query.search ?? "")}
            readonly
            onaction={handleAssignmentAction}
            emptyTitle={m.learning_assignments_title()}
          >
            {#snippet emptyActions()}
              {#if canManageCourses}
                <Button size="sm" onclick={() => (assignmentDialogOpen = true)}>
                  <Plus size={14} />
                  {m.learning_assignments_title()}
                </Button>
              {/if}
            {/snippet}

            {#snippet toolbarActions()}
              {#if canManageCourses}
                <Button size="sm" onclick={() => (assignmentDialogOpen = true)}>
                  <Plus size={14} />
                  {m.learning_assignments_title()}
                </Button>
              {/if}
            {/snippet}
          </OrbisGrid>
        </TabsContent>

        <TabsContent value="quizzes" class="min-h-0 flex-1">
          <OrbisGrid
            columns={quizColumns}
            source={quizRows}
            selectedRowIds={selectedQuizIds}
            loading={quizzesQuery.isLoading}
            height="100%"
            rtl={getLocale() === "ar"}
            clientQuery
            search={quizSearch}
            onquerychange={(query: DataQuery) =>
              (quizSearch = query.search ?? "")}
            readonly
            onaction={handleQuizAction}
            emptyTitle={m.learning_quizzes_title()}
          >
            {#snippet emptyActions()}
              {#if canManageCourses}
                <Button size="sm" onclick={() => (quizDialogOpen = true)}>
                  <Plus size={14} />
                  {m.learning_quizzes_title()}
                </Button>
              {/if}
            {/snippet}

            {#snippet toolbarActions()}
              {#if canManageCourses}
                <Button size="sm" onclick={() => (quizDialogOpen = true)}>
                  <Plus size={14} />
                  {m.learning_quizzes_title()}
                </Button>
              {/if}
            {/snippet}
          </OrbisGrid>
        </TabsContent>

        <TabsContent value="discussions" class="min-h-0 flex-1">
          <OrbisGrid
            columns={discussionColumns}
            source={discussionRows}
            loading={discussionsQuery.isLoading}
            height="100%"
            rtl={getLocale() === "ar"}
            clientQuery
            search={discussionSearch}
            onquerychange={(query: DataQuery) =>
              (discussionSearch = query.search ?? "")}
            readonly
            onaction={handleDiscussionAction}
            emptyTitle={m.learning_discussions_title()}
          >
            {#snippet emptyActions()}
              <Button size="sm" onclick={() => (discussionDialogOpen = true)}>
                <Plus size={14} />
                {m.learning_post_topic()}
              </Button>
            {/snippet}

            {#snippet toolbarActions()}
              <Button size="sm" onclick={() => (discussionDialogOpen = true)}>
                <Plus size={14} />
                {m.learning_post_topic()}
              </Button>
            {/snippet}
          </OrbisGrid>
        </TabsContent>

        <TabsContent value="analytics">
          <div class="grid gap-4 md:grid-cols-2">
            <Card>
              <CardHeader>
                <CardTitle>{m.learning_total_events()}</CardTitle>
              </CardHeader>
              <CardContent class="text-2xl font-semibold">
                {formatNumber(analytics?.total_events ?? 0)}
              </CardContent>
            </Card>
            <Card>
              <CardHeader>
                <CardTitle>{m.learning_completed_lessons()}</CardTitle>
              </CardHeader>
              <CardContent class="text-2xl font-semibold">
                {formatNumber(analytics?.completed_lessons_count ?? 0)}
              </CardContent>
            </Card>
          </div>
        </TabsContent>
      </Tabs>
    {/if}
  </div>

  {#if canManageCourses}
    <SettingsBottomBar
      visible={activeBulkCount > 0}
      isDirty={activeBulkCount > 0}
      isSaving={isBulkProcessing}
      showReset={false}
      statusVariant="primary"
      message={formatNumber(activeBulkCount)}
    >
      {#snippet actions()}
        <Button
          type="button"
          variant="ghost"
          size="sm"
          class="h-7 px-2 text-xs font-medium text-muted-foreground hover:text-foreground"
          onclick={() => {
            selectedCurriculumKeys = new Set();
            selectedAssignmentIds = new Set();
            selectedQuizIds = new Set();
          }}
        >
          {m.common_action_cancel()}
        </Button>
        {#if activeTab === "curriculum" || activeTab === "assignments"}
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="h-7 gap-1.5 px-2.5 text-xs"
            disabled={isBulkProcessing}
            onclick={() => void handleBulkPublishSelected(true)}
          >
            <CheckCircle size={13} />
            {m.learning_publish()}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="h-7 gap-1.5 px-2.5 text-xs"
            disabled={isBulkProcessing}
            onclick={() => void handleBulkPublishSelected(false)}
          >
            <ArchiveBox size={13} />
            {m.learning_unpublish()}
          </Button>
        {/if}
        <Button
          type="button"
          variant="destructive"
          size="sm"
          class="h-7 gap-1.5 px-2.5 text-xs"
          disabled={isBulkProcessing}
          onclick={() => void handleBulkDeleteSelected()}
        >
          <Trash size={13} />
          {m.common_action_delete()}
        </Button>
      {/snippet}
    </SettingsBottomBar>
  {/if}
</div>

<Dialog bind:open={moduleDialogOpen}>
  <DialogContent class="sm:max-w-md">
    <ModuleForm
      {courseId}
      onSuccess={() => (moduleDialogOpen = false)}
      onCancel={() => (moduleDialogOpen = false)}
    />
  </DialogContent>
</Dialog>

<Dialog bind:open={discussionDialogOpen}>
  <DialogContent class="sm:max-w-md">
    <DiscussionForm
      {courseId}
      onSuccess={() => (discussionDialogOpen = false)}
      onCancel={() => (discussionDialogOpen = false)}
    />
  </DialogContent>
</Dialog>

<Dialog bind:open={assignmentDialogOpen}>
  <DialogContent class="sm:max-w-md">
    <form class="space-y-4" onsubmit={handleCreateAssignment}>
      <h2 class="text-base font-semibold">{m.learning_assignments_title()}</h2>
      <div class="space-y-2">
        <Label>{m.learning_course_title_en()}</Label>
        <Input bind:value={assignmentTitle} required />
      </div>
      <div class="space-y-2">
        <Label>{m.learning_course_title_ar()}</Label>
        <Input bind:value={assignmentTitleAr} dir="rtl" />
      </div>
      <div class="space-y-2">
        <Label>Max Score</Label>
        <Input type="number" bind:value={assignmentMaxScore} required />
      </div>
      <div class="flex justify-end gap-2">
        <Button
          type="button"
          variant="outline"
          onclick={() => (assignmentDialogOpen = false)}
        >
          {m.common_action_cancel()}
        </Button>
        <Button type="submit" disabled={createAssignment.isPending}>
          {m.common_action_save()}
        </Button>
      </div>
    </form>
  </DialogContent>
</Dialog>

<Dialog bind:open={quizDialogOpen}>
  <DialogContent class="sm:max-w-md">
    <form class="space-y-4" onsubmit={handleCreateQuiz}>
      <h2 class="text-base font-semibold">{m.learning_quizzes_title()}</h2>
      <div class="space-y-2">
        <Label>{m.learning_course_title_en()}</Label>
        <Input bind:value={quizTitle} required />
      </div>
      <div class="space-y-2">
        <Label>{m.learning_course_title_ar()}</Label>
        <Input bind:value={quizTitleAr} dir="rtl" />
      </div>
      <div class="space-y-2">
        <Label>Max Attempts</Label>
        <Input type="number" bind:value={quizMaxAttempts} min="1" required />
      </div>
      <div class="flex justify-end gap-2">
        <Button
          type="button"
          variant="outline"
          onclick={() => (quizDialogOpen = false)}
        >
          {m.common_action_cancel()}
        </Button>
        <Button type="submit" disabled={createQuiz.isPending}>
          {m.common_action_save()}
        </Button>
      </div>
    </form>
  </DialogContent>
</Dialog>

{#if tree}
  <LessonCreateSheet
    bind:open={lessonSheetOpen}
    {courseId}
    modules={tree.modules}
    initialModuleId={targetModuleId}
    onSuccess={() => {}}
  />
{/if}

<Dialog bind:open={attachDialogOpen}>
  <DialogContent class="sm:max-w-md">
    <form class="space-y-4" onsubmit={handleAttachQuestion}>
      <h2 class="text-base font-semibold">{m.learning_banks_title()}</h2>
      <div class="space-y-2">
        <Label>{m.learning_banks_title()}</Label>
        <Select type="single" bind:value={selectedBankId}>
          <SelectTrigger class="w-full">
            {localizedTitle(
              questionBanks.find((b) => b.id === selectedBankId)?.title ?? "",
              questionBanks.find((b) => b.id === selectedBankId)?.title_ar,
            ) || m.learning_banks_title()}
          </SelectTrigger>
          <SelectContent>
            {#each questionBanks as bank (bank.id)}
              <SelectItem value={bank.id}>
                {localizedTitle(bank.title, bank.title_ar)}
              </SelectItem>
            {/each}
          </SelectContent>
        </Select>
      </div>
      {#if selectedBankId}
        <div class="space-y-2">
          <Label>{m.learning_quizzes_title()}</Label>
          <Select type="single" bind:value={selectedQuestionId}>
            <SelectTrigger class="w-full">
              {selectedQuestionId ? selectedQuestionId.slice(0, 8) : m.common_action_add()}
            </SelectTrigger>
            <SelectContent>
              {#each bankQuestions as q (q.id)}
                <SelectItem value={q.id}>
                  {`${q.question_type} · ${q.id.slice(0, 8)}`}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        </div>
      {/if}
      <div class="space-y-2">
        <Label>Points</Label>
        <Input type="number" min="1" bind:value={attachPoints} required />
      </div>
      <div class="flex justify-end gap-2">
        <Button type="button" variant="outline" onclick={() => (attachDialogOpen = false)}>
          {m.common_action_cancel()}
        </Button>
        <Button type="submit" disabled={!selectedQuestionId || isAttachingQuestion}>
          {m.common_action_save()}
        </Button>
      </div>
    </form>
  </DialogContent>
</Dialog>

<Dialog bind:open={replyDialogOpen}>
  <DialogContent class="sm:max-w-md">
    <form class="space-y-4" onsubmit={handlePostReply}>
      <h2 class="text-base font-semibold">{replyThreadTitle || m.learning_discussions_title()}</h2>
      <div class="space-y-2">
        <Input bind:value={replyBody} placeholder={m.learning_topic_body_placeholder()} required />
      </div>
      <div class="flex justify-end gap-2">
        <Button type="button" variant="outline" onclick={() => (replyDialogOpen = false)}>
          {m.common_action_cancel()}
        </Button>
        <Button type="submit" disabled={!replyBody.trim() || isPostingReply}>
          {m.common_action_save()}
        </Button>
      </div>
    </form>
  </DialogContent>
</Dialog>
