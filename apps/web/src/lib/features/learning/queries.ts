import {
  createMutation,
  createQuery,
  useQueryClient,
} from "@tanstack/svelte-query";
import { api } from "#lib/api";
import type {
  CreateLmsCourseRequest,
  LmsCourseDto,
  LmsQuestionBankDto,
  UpdateLmsCourseRequest,
} from "#lib/api/domains/learning";
import { getLocale } from "#lib/paraglide/runtime";

export const learningKeys = {
  all: ["learning"] as const,
  courses: () => [...learningKeys.all, "courses"] as const,
  courseTree: (courseId: string) =>
    [...learningKeys.all, "course-tree", courseId] as const,
  courseAnalytics: (courseId: string) =>
    [...learningKeys.all, "course-analytics", courseId] as const,
  courseDiscussions: (courseId: string) =>
    [...learningKeys.all, "course-discussions", courseId] as const,
  courseCaliper: (courseId: string) =>
    [...learningKeys.all, "course-caliper", courseId] as const,
  courseAssignments: (courseId: string) =>
    [...learningKeys.all, "course-assignments", courseId] as const,
  courseQuizzes: (courseId: string) =>
    [...learningKeys.all, "course-quizzes", courseId] as const,
  questionBanks: () => [...learningKeys.all, "question-banks"] as const,
  bankQuestions: (bankId: string) =>
    [...learningKeys.all, "bank-questions", bankId] as const,
};

export function localizedTitle(en?: string | null, ar?: string | null): string {
  const isAr = getLocale() === "ar";
  return isAr ? ar || en || "" : en || ar || "";
}

export function createLearningCoursesQuery() {
  return createQuery(() => ({
    queryKey: learningKeys.courses(),
    queryFn: () => api.listLearningCourses(),
  }));
}

export function createLearningQuestionBanksQuery() {
  return createQuery(() => ({
    queryKey: learningKeys.questionBanks(),
    queryFn: () => api.listLearningQuestionBanks(),
  }));
}

export function createLearningQuestionsQuery(bankId: () => string) {
  return createQuery(() => ({
    queryKey: learningKeys.bankQuestions(bankId()),
    queryFn: () => api.listLearningQuestions(bankId()),
    enabled: Boolean(bankId()),
  }));
}

export function createLearningAssignmentsQuery(courseId: () => string) {
  return createQuery(() => ({
    queryKey: learningKeys.courseAssignments(courseId()),
    queryFn: () => api.listLearningAssignments(courseId()),
    enabled: Boolean(courseId()),
  }));
}

export function createLearningQuizzesQuery(courseId: () => string) {
  return createQuery(() => ({
    queryKey: learningKeys.courseQuizzes(courseId()),
    queryFn: () => api.listLearningQuizzes(courseId()),
    enabled: Boolean(courseId()),
  }));
}

export function createLearningCourseTreeQuery(courseId: () => string) {
  return createQuery(() => ({
    queryKey: learningKeys.courseTree(courseId()),
    queryFn: () => api.getLearningCourseTree(courseId()),
    enabled: Boolean(courseId()),
  }));
}

export function createLearningCourseAnalyticsQuery(courseId: () => string) {
  return createQuery(() => ({
    queryKey: learningKeys.courseAnalytics(courseId()),
    queryFn: () => api.getLearningCourseAnalytics(courseId()),
    enabled: Boolean(courseId()),
  }));
}

export function createLearningDiscussionsQuery(courseId: () => string) {
  return createQuery(() => ({
    queryKey: learningKeys.courseDiscussions(courseId()),
    queryFn: () => api.listLearningDiscussions(courseId()),
    enabled: Boolean(courseId()),
  }));
}

export function createLearningCaliperQuery(courseId: () => string) {
  return createQuery(() => ({
    queryKey: learningKeys.courseCaliper(courseId()),
    queryFn: () => api.exportLearningCaliperEvents(courseId()),
    enabled: Boolean(courseId()),
  }));
}

export function createLearningMutations() {
  const queryClient = useQueryClient();

  const createCourse = createMutation(() => ({
    mutationFn: (req: CreateLmsCourseRequest): Promise<LmsCourseDto> =>
      api.createLearningCourse(req),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: learningKeys.courses() });
    },
  }));

  const createModule = createMutation(() => ({
    mutationFn: (input: {
      courseId: string;
      title: string;
      title_ar?: string;
      is_published?: boolean;
    }) =>
      api.createLearningModule(input.courseId, {
        title: input.title,
        title_ar: input.title_ar,
        is_published: input.is_published ?? true,
      }),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseTree(vars.courseId),
      });
    },
  }));

  const createLesson = createMutation(() => ({
    mutationFn: (input: {
      courseId: string;
      moduleId: string;
      title: string;
      title_ar?: string;
      lesson_type?: string;
      is_published?: boolean;
    }) =>
      api.createLearningLesson(input.moduleId, {
        title: input.title,
        title_ar: input.title_ar,
        lesson_type: input.lesson_type,
        is_published: input.is_published ?? true,
      }),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseTree(vars.courseId),
      });
    },
  }));

  const createQuestionBank = createMutation(() => ({
    mutationFn: (req: {
      title: string;
      title_ar?: string;
      subject_id?: string;
    }): Promise<LmsQuestionBankDto> => api.createLearningQuestionBank(req),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.questionBanks(),
      });
    },
  }));

  const deleteQuestionBank = createMutation(() => ({
    mutationFn: (bankId: string) => api.deleteLearningQuestionBank(bankId),
    onSuccess: async () => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.questionBanks(),
      });
    },
  }));

  const importQtiQuestion = createMutation(() => ({
    mutationFn: (input: {
      bankId: string;
      xml: string;
      default_points?: string;
    }) =>
      api.importLearningQtiQuestion(input.bankId, {
        xml: input.xml,
        default_points: input.default_points ?? "5",
      }),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.bankQuestions(vars.bankId),
      });
    },
  }));

  const updateCourse = createMutation(() => ({
    mutationFn: (input: { courseId: string; data: UpdateLmsCourseRequest }) =>
      api.updateLearningCourse(input.courseId, input.data),
    onSuccess: async (_res, vars) => {
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: learningKeys.courses() }),
        queryClient.invalidateQueries({
          queryKey: learningKeys.courseTree(vars.courseId),
        }),
      ]);
    },
  }));

  const deleteCourse = createMutation(() => ({
    mutationFn: (courseId: string) => api.deleteLearningCourse(courseId),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: learningKeys.courses() });
    },
  }));

  const updateModule = createMutation(() => ({
    mutationFn: (input: {
      courseId: string;
      moduleId: string;
      data: {
        title?: string;
        title_ar?: string;
        sort_order?: number;
        is_published?: boolean;
      };
    }) => api.updateLearningModule(input.moduleId, input.data),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseTree(vars.courseId),
      });
    },
  }));

  const deleteModule = createMutation(() => ({
    mutationFn: (input: { courseId: string; moduleId: string }) =>
      api.deleteLearningModule(input.moduleId),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseTree(vars.courseId),
      });
    },
  }));

  const updateLesson = createMutation(() => ({
    mutationFn: (input: {
      courseId: string;
      lessonId: string;
      data: {
        title?: string;
        title_ar?: string;
        lesson_type?: string;
        duration_secs?: number;
        sort_order?: number;
        is_published?: boolean;
      };
    }) => api.updateLearningLesson(input.lessonId, input.data),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseTree(vars.courseId),
      });
    },
  }));

  const deleteLesson = createMutation(() => ({
    mutationFn: (input: { courseId: string; lessonId: string }) =>
      api.deleteLearningLesson(input.lessonId),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseTree(vars.courseId),
      });
    },
  }));

  const createAssignment = createMutation(() => ({
    mutationFn: (input: {
      courseId: string;
      title: string;
      title_ar?: string;
      max_score: string;
      is_published?: boolean;
    }) =>
      api.createLearningAssignment(input.courseId, {
        title: input.title,
        title_ar: input.title_ar,
        max_score: input.max_score,
        is_published: input.is_published ?? true,
      }),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseAssignments(vars.courseId),
      });
    },
  }));

  const updateAssignment = createMutation(() => ({
    mutationFn: (input: {
      courseId: string;
      assignmentId: string;
      data: {
        title?: string;
        title_ar?: string;
        max_score?: string;
        is_published?: boolean;
      };
    }) => api.updateLearningAssignment(input.assignmentId, input.data),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseAssignments(vars.courseId),
      });
    },
  }));

  const deleteAssignment = createMutation(() => ({
    mutationFn: (input: { courseId: string; assignmentId: string }) =>
      api.deleteLearningAssignment(input.assignmentId),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseAssignments(vars.courseId),
      });
    },
  }));

  const createQuiz = createMutation(() => ({
    mutationFn: (input: {
      courseId: string;
      title: string;
      title_ar?: string;
      max_attempts?: number;
      time_limit_mins?: number;
    }) =>
      api.createLearningQuiz(input.courseId, {
        title: input.title,
        title_ar: input.title_ar,
        max_attempts: input.max_attempts ?? 1,
        time_limit_mins: input.time_limit_mins,
      }),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseQuizzes(vars.courseId),
      });
    },
  }));

  const deleteQuiz = createMutation(() => ({
    mutationFn: (input: { courseId: string; quizId: string }) =>
      api.deleteLearningQuiz(input.quizId),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseQuizzes(vars.courseId),
      });
    },
  }));

  const createDiscussion = createMutation(() => ({
    mutationFn: (input: { courseId: string; title: string; body: string }) =>
      api.createLearningDiscussion(input.courseId, {
        title: input.title,
        body: input.body,
      }),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseDiscussions(vars.courseId),
      });
    },
  }));

  const createDiscussionPost = createMutation(() => ({
    mutationFn: (input: { courseId: string; threadId: string; body: string }) =>
      api.createLearningDiscussionPost(input.threadId, {
        body: input.body,
      }),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseDiscussions(vars.courseId),
      });
    },
  }));

  const createQuestion = createMutation(() => ({
    mutationFn: (input: {
      bankId: string;
      data: Parameters<typeof api.createLearningQuestion>[1];
    }) => api.createLearningQuestion(input.bankId, input.data),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.bankQuestions(vars.bankId),
      });
    },
  }));

  const attachQuizQuestion = createMutation(() => ({
    mutationFn: (input: {
      courseId: string;
      quizId: string;
      question_id: string;
      points: string;
    }) =>
      api.attachLearningQuizQuestion(input.quizId, {
        question_id: input.question_id,
        points: input.points,
      }),
    onSuccess: async (_res, vars) => {
      await queryClient.invalidateQueries({
        queryKey: learningKeys.courseQuizzes(vars.courseId),
      });
    },
  }));

  const syncCourseGrades = createMutation(() => ({
    mutationFn: (courseId: string) => api.syncLearningCourseGrades(courseId),
  }));

  return {
    createCourse,
    updateCourse,
    deleteCourse,
    createModule,
    updateModule,
    deleteModule,
    createLesson,
    updateLesson,
    deleteLesson,
    createQuestionBank,
    deleteQuestionBank,
    createQuestion,
    importQtiQuestion,
    createAssignment,
    updateAssignment,
    deleteAssignment,
    createQuiz,
    deleteQuiz,
    attachQuizQuestion,
    createDiscussion,
    createDiscussionPost,
    syncCourseGrades,
  };
}
