import { useMemo } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  loadMobileLivePreferences,
  type MobileLivePreferences,
} from "@/lib/live/preferences";
import {
  cancelLiveSession,
  createLiveSession,
  deleteLiveSession,
  endLiveSession,
  fetchLiveSessions,
  requestLiveJoinToken,
  startLiveSession,
  updateLiveSession,
  type MobileJoinTokenResponse,
  type MobileLiveSession,
} from "@/lib/api/live";
import {
  createDiscussionPost,
  createDiscussionThread,
  fetchCourseAssignments,
  fetchCourseDiscussions,
  fetchCourseQuizzes,
  fetchCourseTree,
  fetchLearningCourses,
  startQuizAttempt,
  submitAssignment,
  submitQuizAttempt,
  upsertLessonProgress,
  type MobileCourse,
} from "@/lib/api/learning";

export const learningDashboardKeys = {
  liveSessions: ["mobile-dashboard", "live-sessions"] as const,
  liveSessionsList: ["live", "sessions"] as const,
  livePreferences: ["live", "preferences"] as const,
  liveJoinToken: (sessionId: string) =>
    ["live", "join-token", sessionId] as const,
  courses: ["mobile-dashboard", "learning-courses"] as const,
  learningCoursesList: ["learning", "courses"] as const,
  tree: (courseId: string) => ["learning", "tree", courseId] as const,
  assignments: (courseId: string) =>
    ["learning", "assignments", courseId] as const,
  quizzes: (courseId: string) => ["learning", "quizzes", courseId] as const,
  discussions: (courseId: string) =>
    ["learning", "discussions", courseId] as const,
};

export function useLiveSessionsListQuery(enabled: boolean) {
  return useQuery<MobileLiveSession[]>({
    queryKey: learningDashboardKeys.liveSessionsList,
    enabled,
    queryFn: fetchLiveSessions,
  });
}

export function useLivePreferencesQuery() {
  return useQuery<MobileLivePreferences>({
    queryKey: learningDashboardKeys.livePreferences,
    queryFn: loadMobileLivePreferences,
    staleTime: Number.POSITIVE_INFINITY,
  });
}

export function useLiveJoinTokenQuery(sessionId?: string) {
  return useQuery<MobileJoinTokenResponse>({
    queryKey: learningDashboardKeys.liveJoinToken(sessionId ?? ""),
    enabled: Boolean(sessionId),
    queryFn: () => requestLiveJoinToken(sessionId!),
    staleTime: 0,
    gcTime: 0,
    refetchOnMount: "always",
    retry: false,
  });
}

export function useCreateLiveSessionMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: { title: string; title_ar?: string }) =>
      createLiveSession(input),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.liveSessionsList,
      });
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.liveSessions,
      });
    },
  });
}

export function useUpdateLiveSessionMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: {
      sessionId: string;
      title: string;
      title_ar?: string;
    }) =>
      updateLiveSession(input.sessionId, {
        title: input.title,
        title_ar: input.title_ar,
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.liveSessionsList,
      });
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.liveSessions,
      });
    },
  });
}

function useLiveSessionActionMutation<T>(
  actionFn: (sessionId: string) => Promise<T>,
) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: actionFn,
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.liveSessionsList,
      });
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.liveSessions,
      });
    },
  });
}

export function useStartLiveSessionMutation() {
  return useLiveSessionActionMutation(startLiveSession);
}

export function useEndLiveSessionMutation() {
  return useLiveSessionActionMutation(endLiveSession);
}

export function useCancelLiveSessionMutation() {
  return useLiveSessionActionMutation(cancelLiveSession);
}

export function useDeleteLiveSessionMutation() {
  return useLiveSessionActionMutation(deleteLiveSession);
}

export function useLearningCoursesListQuery(enabled: boolean) {
  return useQuery<MobileCourse[]>({
    queryKey: learningDashboardKeys.learningCoursesList,
    enabled,
    queryFn: fetchLearningCourses,
  });
}

export function useLiveSessionsDashboardQuery(enabled: boolean) {
  const query = useQuery({
    queryKey: learningDashboardKeys.liveSessions,
    queryFn: fetchLiveSessions,
    enabled,
    staleTime: 30_000,
  });

  const activeOrScheduled = useMemo<MobileLiveSession[]>(() => {
    const all = query.data ?? [];
    return all
      .filter((s) => s.status === "live" || s.status === "scheduled")
      .sort((a, b) => {
        if (a.status === "live" && b.status !== "live") return -1;
        if (a.status !== "live" && b.status === "live") return 1;
        return (a.scheduled_start_at ?? "").localeCompare(
          b.scheduled_start_at ?? "",
        );
      })
      .slice(0, 4);
  }, [query.data]);

  return {
    sessions: activeOrScheduled,
    isLoading: query.isLoading,
    refetch: query.refetch,
  };
}

export function useLearningCoursesDashboardQuery(options: {
  enabled: boolean;
}) {
  const query = useQuery({
    queryKey: learningDashboardKeys.courses,
    queryFn: () => fetchLearningCourses(),
    enabled: options.enabled,
    staleTime: 60_000,
  });

  const courses = useMemo<MobileCourse[]>(() => {
    return (query.data ?? []).slice(0, 4);
  }, [query.data]);

  return {
    courses,
    isLoading: query.isLoading,
    refetch: query.refetch,
  };
}

export function useCourseDetailQueries(options: {
  courseId: string;
  studentId: string;
  activeTab: "lessons" | "assignments" | "quizzes" | "discussions";
}) {
  const { courseId, studentId, activeTab } = options;
  const queryClient = useQueryClient();

  const treeQuery = useQuery({
    queryKey: learningDashboardKeys.tree(courseId),
    enabled: Boolean(courseId),
    queryFn: () => fetchCourseTree(courseId),
  });

  const assignmentsQuery = useQuery({
    queryKey: learningDashboardKeys.assignments(courseId),
    enabled: Boolean(courseId) && activeTab === "assignments",
    queryFn: () => fetchCourseAssignments(courseId),
  });

  const quizzesQuery = useQuery({
    queryKey: learningDashboardKeys.quizzes(courseId),
    enabled: Boolean(courseId) && activeTab === "quizzes",
    queryFn: () => fetchCourseQuizzes(courseId),
  });

  const discussionsQuery = useQuery({
    queryKey: learningDashboardKeys.discussions(courseId),
    enabled: Boolean(courseId) && activeTab === "discussions",
    queryFn: () => fetchCourseDiscussions(courseId),
  });

  const completeLessonMutation = useMutation({
    mutationFn: (lessonId: string) =>
      upsertLessonProgress(lessonId, {
        student_id: studentId,
        course_id: courseId,
        progress_pct: 100,
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.tree(courseId),
      });
    },
  });

  const submitAssignmentMutation = useMutation({
    mutationFn: (input: { assignmentId: string; textBody?: string }) =>
      submitAssignment(input.assignmentId, {
        student_id: studentId,
        text_body: input.textBody,
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.assignments(courseId),
      });
    },
  });

  const startQuizMutation = useMutation({
    mutationFn: (quizId: string) =>
      startQuizAttempt(quizId, { student_id: studentId }),
  });

  const submitQuizMutation = useMutation({
    mutationFn: (input: {
      attemptId: string;
      answers: { question_id: string; answer: unknown }[];
    }) => submitQuizAttempt(input.attemptId, { answers: input.answers }),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.quizzes(courseId),
      });
    },
  });

  const createThreadMutation = useMutation({
    mutationFn: (input: { title: string; body: string }) =>
      createDiscussionThread(courseId, input),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.discussions(courseId),
      });
    },
  });

  const replyMutation = useMutation({
    mutationFn: (input: { threadId: string; body: string }) =>
      createDiscussionPost(input.threadId, { body: input.body }),
    onSuccess: () => {
      void queryClient.invalidateQueries({
        queryKey: learningDashboardKeys.discussions(courseId),
      });
    },
  });

  return {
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
  };
}
