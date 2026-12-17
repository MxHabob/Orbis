import type { ApiTransport } from "../transport";

export interface LmsCourseDto {
  id: string;
  org_id: string;
  subject_id?: string | null;
  section_subject_id?: string | null;
  title: string;
  title_ar?: string | null;
  description?: string | null;
  status: string;
}

export interface LmsLessonDto {
  id: string;
  module_id: string;
  title: string;
  title_ar?: string | null;
  lesson_type: string;
  storage_object_key?: string | null;
  duration_secs?: number | null;
  sort_order: number;
  is_published: boolean;
}

export interface LmsModuleDto {
  id: string;
  course_id: string;
  title: string;
  title_ar?: string | null;
  sort_order: number;
  is_published: boolean;
  lessons: LmsLessonDto[];
}

export interface LmsCourseTreeDto {
  course: LmsCourseDto;
  modules: LmsModuleDto[];
}

export interface LmsSyncGradesDto {
  course_id: string;
  section_subject_id: string;
  synced_students: number;
}

export interface LmsCourseAnalyticsDto {
  course_id: string;
  total_events: number;
  completed_lessons_count: number;
}

export interface CreateLmsCourseRequest {
  subject_id?: string;
  section_subject_id?: string;
  title: string;
  title_ar?: string;
  description?: string;
}

export interface LmsQuestionBankDto {
  id: string;
  title: string;
  title_ar?: string | null;
}

export interface LmsQuestionDto {
  id: string;
  bank_id: string;
  question_type: string;
  default_points: string;
}

export interface LmsDiscussionThreadDto {
  id: string;
  course_id: string;
  title: string;
  is_pinned: boolean;
}

export interface LmsLtiConfigDto {
  protocol: string;
  supported_services: string[];
  oidc_auth_path: string;
  launch_path: string;
}

export interface LmsCaliperEnvelopeDto {
  "@context": string;
  sensor: string;
  data_version: string;
  data: Record<string, unknown>[];
}

export interface LmsAssignmentDto {
  id: string;
  course_id: string;
  assessment_instrument_id?: string | null;
  title: string;
  title_ar?: string | null;
  submission_mode: string;
  max_score: string;
  is_published: boolean;
}

export interface LmsQuizDto {
  id: string;
  course_id: string;
  title: string;
  max_attempts: number;
}

export interface UpdateLmsCourseRequest {
  subject_id?: string;
  section_subject_id?: string;
  title?: string;
  title_ar?: string;
  description?: string;
  status?: "draft" | "published" | "archived";
}

export function createLearningApi(transport: ApiTransport) {
  return {
    async listLearningCourses(
      sectionSubjectId?: string,
    ): Promise<LmsCourseDto[]> {
      const query = sectionSubjectId
        ? `?section_subject_id=${encodeURIComponent(sectionSubjectId)}`
        : "";
      const res = await transport.fetchApi<LmsCourseDto[]>(
        `/api/v1/learning/courses${query}`,
      );
      return Array.isArray(res) ? res : [];
    },

    async createLearningCourse(
      req: CreateLmsCourseRequest,
    ): Promise<LmsCourseDto> {
      return transport.fetchApi<LmsCourseDto>("/api/v1/learning/courses", {
        method: "POST",
        body: JSON.stringify(req),
      });
    },

    async getLearningCourseTree(courseId: string): Promise<LmsCourseTreeDto> {
      return transport.fetchApi<LmsCourseTreeDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/tree`,
      );
    },

    async createLearningModule(
      courseId: string,
      req: {
        title: string;
        title_ar?: string;
        sort_order?: number;
        is_published?: boolean;
      },
    ): Promise<LmsModuleDto> {
      return transport.fetchApi<LmsModuleDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/modules`,
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async createLearningLesson(
      moduleId: string,
      req: {
        title: string;
        title_ar?: string;
        lesson_type?: string;
        duration_secs?: number;
        is_published?: boolean;
      },
    ): Promise<LmsLessonDto> {
      return transport.fetchApi<LmsLessonDto>(
        `/api/v1/learning/modules/${encodeURIComponent(moduleId)}/lessons`,
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async getLearningCourseAnalytics(
      courseId: string,
    ): Promise<LmsCourseAnalyticsDto> {
      return transport.fetchApi<LmsCourseAnalyticsDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/analytics`,
      );
    },

    async syncLearningCourseGrades(
      courseId: string,
    ): Promise<LmsSyncGradesDto> {
      return transport.fetchApi<LmsSyncGradesDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/sync-grades`,
        { method: "POST" },
      );
    },

    async createLearningQuestionBank(req: {
      title: string;
      title_ar?: string;
      subject_id?: string;
    }): Promise<LmsQuestionBankDto> {
      return transport.fetchApi<LmsQuestionBankDto>(
        "/api/v1/learning/question-banks",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async importLearningQtiQuestion(
      bankId: string,
      req: { xml: string; default_points?: string },
    ): Promise<LmsQuestionDto> {
      return transport.fetchApi<LmsQuestionDto>(
        `/api/v1/learning/question-banks/${encodeURIComponent(bankId)}/import-qti`,
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async listLearningDiscussions(
      courseId: string,
    ): Promise<LmsDiscussionThreadDto[]> {
      const res = await transport.fetchApi<LmsDiscussionThreadDto[]>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/discussions`,
      );
      return Array.isArray(res) ? res : [];
    },

    async createLearningDiscussion(
      courseId: string,
      req: { title: string; body: string },
    ): Promise<LmsDiscussionThreadDto> {
      return transport.fetchApi<LmsDiscussionThreadDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/discussions`,
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async exportLearningCaliperEvents(
      courseId: string,
    ): Promise<LmsCaliperEnvelopeDto> {
      return transport.fetchApi<LmsCaliperEnvelopeDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/caliper-events`,
      );
    },

    async getLearningLtiConfig(): Promise<LmsLtiConfigDto> {
      return transport.fetchApi<LmsLtiConfigDto>("/api/v1/learning/lti/config");
    },

    async updateLearningCourse(
      courseId: string,
      req: UpdateLmsCourseRequest,
    ): Promise<LmsCourseDto> {
      return transport.fetchApi<LmsCourseDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}`,
        { method: "PATCH", body: JSON.stringify(req) },
      );
    },

    async deleteLearningCourse(
      courseId: string,
    ): Promise<{ deleted: boolean; id: string }> {
      return transport.fetchApi<{ deleted: boolean; id: string }>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}`,
        { method: "DELETE" },
      );
    },

    async updateLearningModule(
      moduleId: string,
      req: {
        title?: string;
        title_ar?: string;
        sort_order?: number;
        is_published?: boolean;
      },
    ): Promise<LmsModuleDto> {
      return transport.fetchApi<LmsModuleDto>(
        `/api/v1/learning/modules/${encodeURIComponent(moduleId)}`,
        { method: "PATCH", body: JSON.stringify(req) },
      );
    },

    async deleteLearningModule(
      moduleId: string,
    ): Promise<{ deleted: boolean; id: string }> {
      return transport.fetchApi<{ deleted: boolean; id: string }>(
        `/api/v1/learning/modules/${encodeURIComponent(moduleId)}`,
        { method: "DELETE" },
      );
    },

    async updateLearningLesson(
      lessonId: string,
      req: {
        title?: string;
        title_ar?: string;
        lesson_type?: string;
        duration_secs?: number;
        sort_order?: number;
        is_published?: boolean;
      },
    ): Promise<LmsLessonDto> {
      return transport.fetchApi<LmsLessonDto>(
        `/api/v1/learning/lessons/${encodeURIComponent(lessonId)}`,
        { method: "PATCH", body: JSON.stringify(req) },
      );
    },

    async deleteLearningLesson(
      lessonId: string,
    ): Promise<{ deleted: boolean; id: string }> {
      return transport.fetchApi<{ deleted: boolean; id: string }>(
        `/api/v1/learning/lessons/${encodeURIComponent(lessonId)}`,
        { method: "DELETE" },
      );
    },

    async listLearningQuestionBanks(): Promise<LmsQuestionBankDto[]> {
      const res = await transport.fetchApi<LmsQuestionBankDto[]>(
        "/api/v1/learning/question-banks",
      );
      return Array.isArray(res) ? res : [];
    },

    async deleteLearningQuestionBank(
      bankId: string,
    ): Promise<{ deleted: boolean; id: string }> {
      return transport.fetchApi<{ deleted: boolean; id: string }>(
        `/api/v1/learning/question-banks/${encodeURIComponent(bankId)}`,
        { method: "DELETE" },
      );
    },

    async listLearningQuestions(bankId: string): Promise<LmsQuestionDto[]> {
      const res = await transport.fetchApi<LmsQuestionDto[]>(
        `/api/v1/learning/question-banks/${encodeURIComponent(bankId)}/questions`,
      );
      return Array.isArray(res) ? res : [];
    },

    async listLearningAssignments(
      courseId: string,
    ): Promise<LmsAssignmentDto[]> {
      const res = await transport.fetchApi<LmsAssignmentDto[]>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/assignments`,
      );
      return Array.isArray(res) ? res : [];
    },

    async createLearningAssignment(
      courseId: string,
      req: {
        title: string;
        title_ar?: string;
        max_score: string;
        is_published?: boolean;
      },
    ): Promise<LmsAssignmentDto> {
      return transport.fetchApi<LmsAssignmentDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/assignments`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },

    async updateLearningAssignment(
      assignmentId: string,
      req: {
        title?: string;
        title_ar?: string;
        max_score?: string;
        is_published?: boolean;
      },
    ): Promise<LmsAssignmentDto> {
      return transport.fetchApi<LmsAssignmentDto>(
        `/api/v1/learning/assignments/${encodeURIComponent(assignmentId)}`,
        { method: "PATCH", body: JSON.stringify(req) },
      );
    },

    async deleteLearningAssignment(
      assignmentId: string,
    ): Promise<{ deleted: boolean; id: string }> {
      return transport.fetchApi<{ deleted: boolean; id: string }>(
        `/api/v1/learning/assignments/${encodeURIComponent(assignmentId)}`,
        { method: "DELETE" },
      );
    },

    async listLearningQuizzes(courseId: string): Promise<LmsQuizDto[]> {
      const res = await transport.fetchApi<LmsQuizDto[]>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/quizzes`,
      );
      return Array.isArray(res) ? res : [];
    },

    async createLearningQuiz(
      courseId: string,
      req: {
        title: string;
        title_ar?: string;
        max_attempts?: number;
        time_limit_mins?: number;
      },
    ): Promise<LmsQuizDto> {
      return transport.fetchApi<LmsQuizDto>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/quizzes`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },

    async deleteLearningQuiz(
      quizId: string,
    ): Promise<{ deleted: boolean; id: string }> {
      return transport.fetchApi<{ deleted: boolean; id: string }>(
        `/api/v1/learning/quizzes/${encodeURIComponent(quizId)}`,
        { method: "DELETE" },
      );
    },

    async upsertLearningLessonProgress(
      lessonId: string,
      req: {
        student_id: string;
        course_id: string;
        progress_pct: number;
        last_position_secs?: number;
      },
    ): Promise<{
      lesson_id: string;
      student_id: string;
      status: string;
      progress_pct: number;
      last_position_secs: number | null;
    }> {
      return transport.fetchApi(
        `/api/v1/learning/lessons/${encodeURIComponent(lessonId)}/progress`,
        { method: "PUT", body: JSON.stringify(req) },
      );
    },

    async submitLearningAssignment(
      assignmentId: string,
      req: {
        student_id: string;
        text_body?: string;
        attachment_keys?: string[];
      },
    ): Promise<{
      id: string;
      assignment_id: string;
      student_id: string;
      status: string;
    }> {
      return transport.fetchApi(
        `/api/v1/learning/assignments/${encodeURIComponent(assignmentId)}/submissions`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },

    async gradeLearningSubmission(
      submissionId: string,
      req: { score: string; feedback?: string },
    ): Promise<{ id: string; status: string }> {
      return transport.fetchApi(
        `/api/v1/learning/submissions/${encodeURIComponent(submissionId)}/grade`,
        { method: "PUT", body: JSON.stringify(req) },
      );
    },

    async createLearningQuestion(
      bankId: string,
      req: {
        question_type: string;
        difficulty?: string;
        prompt: unknown;
        options?: unknown;
        answer_key?: unknown;
        default_points: string;
      },
    ): Promise<LmsQuestionDto> {
      return transport.fetchApi<LmsQuestionDto>(
        `/api/v1/learning/question-banks/${encodeURIComponent(bankId)}/questions`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },

    async attachLearningQuizQuestion(
      quizId: string,
      req: { question_id: string; points: string; sort_order?: number },
    ): Promise<{ attached: boolean }> {
      return transport.fetchApi<{ attached: boolean }>(
        `/api/v1/learning/quizzes/${encodeURIComponent(quizId)}/questions`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },

    async startLearningQuizAttempt(
      quizId: string,
      req: { student_id: string },
    ): Promise<{
      id: string;
      quiz_id: string;
      student_id: string;
      status: string;
      total_score: string | null;
      max_score: string | null;
    }> {
      return transport.fetchApi(
        `/api/v1/learning/quizzes/${encodeURIComponent(quizId)}/attempts`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },

    async submitLearningQuizAttempt(
      attemptId: string,
      req: { answers: Array<{ question_id: string; answer: unknown }> },
    ): Promise<{
      id: string;
      quiz_id: string;
      student_id: string;
      status: string;
      total_score: string | null;
      max_score: string | null;
    }> {
      return transport.fetchApi(
        `/api/v1/learning/attempts/${encodeURIComponent(attemptId)}/submit`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },

    async createLearningDiscussionPost(
      threadId: string,
      req: { body: string },
    ): Promise<{
      id: string;
      thread_id: string;
      body: string;
      author_user_id: string;
      created_at: string;
    }> {
      return transport.fetchApi(
        `/api/v1/learning/discussions/${encodeURIComponent(threadId)}/posts`,
        { method: "POST", body: JSON.stringify(req) },
      );
    },
  };
}
