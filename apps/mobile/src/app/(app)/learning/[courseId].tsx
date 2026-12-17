import { useLocalSearchParams, useRouter } from "expo-router";
import React, { useState } from "react";
import { View } from "react-native";
import { Header } from "@/components/header";
import { Divider } from "@/components/layout/divider";
import { ScreenScrollView } from "@/components/layout/screen-scroll-view";
import { Section } from "@/components/layout/section";
import {
  AssignmentSubmissionDrawer,
  DiscussionReplyDrawer,
  DiscussionThreadDrawer,
  LessonReaderDrawer,
} from "@/components/learning/learning-drawers";
import type { DiscussionThreadFormValues } from "@/components/learning/learning-forms";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { EmptyState } from "@/components/ui/empty-state";
import { ListItem } from "@/components/ui/list-item";
import { SegmentedControl } from "@/components/ui/segmented-control";
import { Skeleton } from "@/components/ui/skeleton";
import { useToast } from "@/components/ui/toast";
import { useCourseDetailQueries } from "@/hooks/use-learning-queries";
import { useAuth } from "@/lib/api";
import type {
  MobileDiscussionThread,
  MobileLesson,
  MobileQuiz,
} from "@/lib/api/learning";
import { useI18n } from "@/lib/i18n";

type CourseTab = "lessons" | "assignments" | "quizzes" | "discussions";

export default function CourseDetailScreen() {
  const router = useRouter();
  const { t, isArabic, formatDate } = useI18n();
  const { user } = useAuth();
  const toast = useToast();
  const { courseId, title } = useLocalSearchParams<{
    courseId: string;
    title?: string;
  }>();

  const [activeTab, setActiveTab] = useState<CourseTab>("lessons");
  const [completedLessons, setCompletedLessons] = useState<Set<string>>(
    () => new Set(),
  );
  const [activeLesson, setActiveLesson] = useState<MobileLesson | null>(null);
  const [submitTargetId, setSubmitTargetId] = useState<string | null>(null);
  const [activeThread, setActiveThread] =
    useState<MobileDiscussionThread | null>(null);
  const [newThreadOpen, setNewThreadOpen] = useState(false);
  const [activeQuizAttempt, setActiveQuizAttempt] = useState<{
    quiz: MobileQuiz;
    attemptId: string;
  } | null>(null);

  const studentId = user?.id ?? "";

  const {
    treeQuery,
    assignmentsQuery,
    quizzesQuery,
    discussionsQuery,
    completeLessonMutation,
    submitAssignmentMutation,
    startQuizMutation,
    submitQuizMutation,
    createThreadMutation,
    replyMutation,
  } = useCourseDetailQueries({
    courseId,
    studentId,
    activeTab,
  });

  const headerTitle =
    title ||
    (treeQuery.data?.course
      ? isArabic && treeQuery.data.course.title_ar
        ? treeQuery.data.course.title_ar
        : treeQuery.data.course.title
      : t("learning_title"));

  const modules = treeQuery.data?.modules ?? [];
  const assignments = assignmentsQuery.data ?? [];
  const quizzes = quizzesQuery.data ?? [];
  const discussions = discussionsQuery.data ?? [];

  function handleRefresh() {
    if (activeTab === "lessons") return treeQuery.refetch();
    if (activeTab === "assignments") return assignmentsQuery.refetch();
    if (activeTab === "quizzes") return quizzesQuery.refetch();
    return discussionsQuery.refetch();
  }

  function handleCompleteLesson(lessonId: string) {
    completeLessonMutation.mutate(lessonId, {
      onSuccess: () => {
        setCompletedLessons((prev) => new Set([...prev, lessonId]));
        setActiveLesson(null);
        toast.success(t("learning_saved"));
      },
      onError: () => toast.error(t("common_error")),
    });
  }

  function handleSubmitAssignment(textBody: string) {
    if (!submitTargetId) return;
    submitAssignmentMutation.mutate(
      { assignmentId: submitTargetId, textBody },
      {
        onSuccess: () => {
          setSubmitTargetId(null);
          toast.success(t("learning_submitted"));
        },
        onError: () => toast.error(t("common_error")),
      },
    );
  }

  function handleStartQuiz(quiz: MobileQuiz) {
    startQuizMutation.mutate(quiz.id, {
      onSuccess: (attempt) => {
        setActiveQuizAttempt({ quiz, attemptId: attempt.id });
        toast.success(t("learning_quiz_started"));
      },
      onError: () => toast.error(t("common_error")),
    });
  }

  function handleSubmitQuiz() {
    if (!activeQuizAttempt) return;
    submitQuizMutation.mutate(
      { attemptId: activeQuizAttempt.attemptId, answers: [] },
      {
        onSuccess: () => {
          setActiveQuizAttempt(null);
          toast.success(t("learning_quiz_submitted"));
        },
        onError: () => toast.error(t("common_error")),
      },
    );
  }

  function handleReply(body: string) {
    if (!activeThread) return;
    replyMutation.mutate(
      { threadId: activeThread.id, body },
      {
        onSuccess: () => {
          setActiveThread(null);
          toast.success(t("learning_saved"));
        },
        onError: () => toast.error(t("common_error")),
      },
    );
  }

  function handleCreateThread(values: DiscussionThreadFormValues) {
    createThreadMutation.mutate(values, {
      onSuccess: () => {
        setNewThreadOpen(false);
        toast.success(t("learning_saved"));
      },
      onError: () => toast.error(t("common_error")),
    });
  }

  return (
    <View className="flex-1 bg-background">
      <Header title={headerTitle} showBack onBack={() => router.back()} />

      <View className="px-four pt-three">
        <SegmentedControl
          value={activeTab}
          onChange={setActiveTab}
          options={[
            { value: "lessons", label: t("learning_tab_lessons") },
            { value: "assignments", label: t("learning_tab_assignments") },
            { value: "quizzes", label: t("learning_tab_quizzes") },
            { value: "discussions", label: t("learning_tab_discussions") },
          ]}
        />
      </View>

      <ScreenScrollView
        edges={["bottom", "left", "right"]}
        onRefresh={handleRefresh}
        refreshing={
          treeQuery.isRefetching ||
          assignmentsQuery.isRefetching ||
          quizzesQuery.isRefetching ||
          discussionsQuery.isRefetching
        }
        contentContainerStyle={{
          width: "100%",
          maxWidth: 680,
          alignSelf: "center",
          paddingHorizontal: 16,
          paddingTop: 12,
          paddingBottom: 100,
          gap: 16,
        }}
      >
        {activeTab === "lessons" ? (
          treeQuery.isLoading ? (
            <View className="gap-three rounded-md border border-border bg-card p-three">
              <Skeleton width="100%" height={44} borderRadius={6} />
              <Skeleton width="100%" height={44} borderRadius={6} />
            </View>
          ) : modules.length === 0 ? (
            <EmptyState
              title={t("learning_tab_lessons")}
              description={t("learning_no_lessons")}
            />
          ) : (
            modules.map((mod) => (
              <Section
                key={mod.id}
                title={isArabic && mod.title_ar ? mod.title_ar : mod.title}
              >
                <View className="overflow-hidden rounded-md border border-border bg-card">
                  {mod.lessons.map((lesson, idx) => {
                    const isDone = completedLessons.has(lesson.id);
                    return (
                      <React.Fragment key={lesson.id}>
                        {idx > 0 && <Divider />}
                        <ListItem
                          title={
                            isArabic && lesson.title_ar
                              ? lesson.title_ar
                              : lesson.title
                          }
                          onPress={() => setActiveLesson(lesson)}
                          right={
                            isDone ? (
                              <Badge size="sm" variant="success">
                                {t("learning_completed")}
                              </Badge>
                            ) : (
                              <Button
                                size="xs"
                                variant="outline"
                                loading={completeLessonMutation.isPending}
                                onPress={() => handleCompleteLesson(lesson.id)}
                              >
                                {t("learning_mark_complete")}
                              </Button>
                            )
                          }
                        />
                      </React.Fragment>
                    );
                  })}
                </View>
              </Section>
            ))
          )
        ) : activeTab === "assignments" ? (
          assignmentsQuery.isLoading ? (
            <View className="gap-three rounded-md border border-border bg-card p-three">
              <Skeleton width="100%" height={44} borderRadius={6} />
              <Skeleton width="100%" height={44} borderRadius={6} />
            </View>
          ) : assignments.length === 0 ? (
            <EmptyState
              title={t("learning_tab_assignments")}
              description={t("learning_no_assignments")}
            />
          ) : (
            <View className="overflow-hidden rounded-md border border-border bg-card">
              {assignments.map((item, idx) => (
                <React.Fragment key={item.id}>
                  {idx > 0 && <Divider />}
                  <ListItem
                    title={
                      isArabic && item.title_ar ? item.title_ar : item.title
                    }
                    subtitle={
                      item.due_at
                        ? formatDate(item.due_at, "datetime")
                        : undefined
                    }
                    right={
                      <Button
                        size="xs"
                        onPress={() => setSubmitTargetId(item.id)}
                      >
                        {t("learning_submit")}
                      </Button>
                    }
                  />
                </React.Fragment>
              ))}
            </View>
          )
        ) : activeTab === "quizzes" ? (
          quizzesQuery.isLoading ? (
            <View className="gap-three rounded-md border border-border bg-card p-three">
              <Skeleton width="100%" height={44} borderRadius={6} />
            </View>
          ) : quizzes.length === 0 ? (
            <EmptyState
              title={t("learning_tab_quizzes")}
              description={t("learning_no_quizzes")}
            />
          ) : (
            <View className="overflow-hidden rounded-md border border-border bg-card">
              {quizzes.map((quiz, idx) => (
                <React.Fragment key={quiz.id}>
                  {idx > 0 && <Divider />}
                  <ListItem
                    title={quiz.title}
                    right={
                      <Button
                        size="xs"
                        loading={startQuizMutation.isPending}
                        onPress={() => handleStartQuiz(quiz)}
                      >
                        {t("learning_start_quiz")}
                      </Button>
                    }
                  />
                </React.Fragment>
              ))}
            </View>
          )
        ) : (
          <View className="gap-three">
            <View className="flex-row justify-end">
              <Button
                size="sm"
                variant="outline"
                onPress={() => setNewThreadOpen(true)}
              >
                {t("learning_new_discussion")}
              </Button>
            </View>

            {discussionsQuery.isLoading ? (
              <View className="gap-three rounded-md border border-border bg-card p-three">
                <Skeleton width="100%" height={44} borderRadius={6} />
              </View>
            ) : discussions.length === 0 ? (
              <EmptyState
                title={t("learning_tab_discussions")}
                description={t("learning_no_discussions")}
              />
            ) : (
              <View className="overflow-hidden rounded-md border border-border bg-card">
                {discussions.map((thread, idx) => (
                  <React.Fragment key={thread.id}>
                    {idx > 0 && <Divider />}
                    <ListItem
                      title={thread.title}
                      subtitle={thread.body}
                      onPress={() => setActiveThread(thread)}
                      right={
                        <Button
                          size="xs"
                          variant="outline"
                          onPress={() => setActiveThread(thread)}
                        >
                          {t("learning_reply")}
                        </Button>
                      }
                    />
                  </React.Fragment>
                ))}
              </View>
            )}
          </View>
        )}
      </ScreenScrollView>

      <LessonReaderDrawer
        lesson={activeLesson}
        isCompleted={
          activeLesson ? completedLessons.has(activeLesson.id) : false
        }
        isSubmitting={completeLessonMutation.isPending}
        onClose={() => setActiveLesson(null)}
        onComplete={handleCompleteLesson}
      />

      <AssignmentSubmissionDrawer
        visible={Boolean(submitTargetId)}
        isSubmitting={submitAssignmentMutation.isPending}
        onClose={() => setSubmitTargetId(null)}
        onSubmit={handleSubmitAssignment}
      />

      <DiscussionReplyDrawer
        thread={activeThread}
        isSubmitting={replyMutation.isPending}
        onClose={() => setActiveThread(null)}
        onSubmit={handleReply}
      />

      <DiscussionThreadDrawer
        visible={newThreadOpen}
        isSubmitting={createThreadMutation.isPending}
        onClose={() => setNewThreadOpen(false)}
        onSubmit={handleCreateThread}
      />

      <Dialog
        visible={Boolean(activeQuizAttempt)}
        onClose={() => setActiveQuizAttempt(null)}
      >
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{activeQuizAttempt?.quiz.title ?? ""}</DialogTitle>
            <DialogDescription>{t("learning_quiz_started")}</DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              size="sm"
              variant="outline"
              onPress={() => setActiveQuizAttempt(null)}
            >
              {t("common_cancel")}
            </Button>
            <Button
              size="sm"
              loading={submitQuizMutation.isPending}
              onPress={handleSubmitQuiz}
            >
              {t("learning_submit_quiz")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </View>
  );
}
