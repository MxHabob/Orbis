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

export function createLearningApi(transport: ApiTransport) {
  return {
    async listLearningCourses(
      sectionSubjectId?: string,
    ): Promise<LmsCourseDto[]> {
      const query = sectionSubjectId
        ? `?section_subject_id=${encodeURIComponent(sectionSubjectId)}`
        : "";
      const res = await transport.fetchApi<{ data: LmsCourseDto[] }>(
        `/api/v1/learning/courses${query}`,
      );
      return res.data ?? [];
    },

    async createLearningCourse(
      req: CreateLmsCourseRequest,
    ): Promise<LmsCourseDto> {
      const res = await transport.fetchApi<{ data: LmsCourseDto }>(
        "/api/v1/learning/courses",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
      return res.data;
    },

    async getLearningCourseTree(courseId: string): Promise<LmsCourseTreeDto> {
      const res = await transport.fetchApi<{ data: LmsCourseTreeDto }>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/tree`,
      );
      return res.data;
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
      const res = await transport.fetchApi<{ data: LmsModuleDto }>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/modules`,
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
      return res.data;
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
      const res = await transport.fetchApi<{ data: LmsLessonDto }>(
        `/api/v1/learning/modules/${encodeURIComponent(moduleId)}/lessons`,
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
      return res.data;
    },

    async getLearningCourseAnalytics(
      courseId: string,
    ): Promise<LmsCourseAnalyticsDto> {
      const res = await transport.fetchApi<{ data: LmsCourseAnalyticsDto }>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/analytics`,
      );
      return res.data;
    },

    async createLearningQuestionBank(req: {
      title: string;
      title_ar?: string;
      subject_id?: string;
    }): Promise<LmsQuestionBankDto> {
      const res = await transport.fetchApi<{ data: LmsQuestionBankDto }>(
        "/api/v1/learning/question-banks",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
      return res.data;
    },

    async importLearningQtiQuestion(
      bankId: string,
      req: { xml: string; default_points?: string },
    ): Promise<LmsQuestionDto> {
      const res = await transport.fetchApi<{ data: LmsQuestionDto }>(
        `/api/v1/learning/question-banks/${encodeURIComponent(bankId)}/import-qti`,
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
      return res.data;
    },

    async listLearningDiscussions(
      courseId: string,
    ): Promise<LmsDiscussionThreadDto[]> {
      const res = await transport.fetchApi<{ data: LmsDiscussionThreadDto[] }>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/discussions`,
      );
      return res.data ?? [];
    },

    async createLearningDiscussion(
      courseId: string,
      req: { title: string; body: string },
    ): Promise<LmsDiscussionThreadDto> {
      const res = await transport.fetchApi<{ data: LmsDiscussionThreadDto }>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/discussions`,
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
      return res.data;
    },

    async exportLearningCaliperEvents(
      courseId: string,
    ): Promise<LmsCaliperEnvelopeDto> {
      const res = await transport.fetchApi<{ data: LmsCaliperEnvelopeDto }>(
        `/api/v1/learning/courses/${encodeURIComponent(courseId)}/caliper-events`,
      );
      return res.data;
    },

    async getLearningLtiConfig(): Promise<LmsLtiConfigDto> {
      const res = await transport.fetchApi<{ data: LmsLtiConfigDto }>(
        "/api/v1/learning/lti/config",
      );
      return res.data;
    },
  };
}
