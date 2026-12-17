import {
  createLearningDiscussion,
  createLearningDiscussionPost,
  getLearningCourseTree,
  listLearningAssignments,
  listLearningCourses,
  listLearningDiscussions,
  listLearningQuizzes,
  startLearningQuizAttempt,
  submitLearningAssignment,
  submitLearningQuizAttempt,
  upsertLearningLessonProgress,
} from "@orbis/sdk";
import { api } from "./client";

export interface MobileCourse {
  id: string;
  subject_id?: string | null;
  subject_name?: string | null;
  subject_name_ar?: string | null;
  subject_color?: string | null;
  module_count?: number;
  lesson_count?: number;
  completed_lesson_count?: number;
  assignment_count?: number;
  quiz_count?: number;
  progress_pct?: number;
  title: string;
  title_ar?: string | null;
  description?: string | null;
  status: string;
}

export interface MobileLesson {
  id: string;
  module_id: string;
  title: string;
  title_ar?: string | null;
  lesson_type: string;
  content_json?: string | null;
  duration_secs?: number | null;
  sort_order: number;
}

export interface MobileModule {
  id: string;
  course_id: string;
  title: string;
  title_ar?: string | null;
  sort_order: number;
  lessons: MobileLesson[];
}

export interface MobileCourseTree {
  course: MobileCourse;
  modules: MobileModule[];
}

export interface MobileAssignment {
  id: string;
  course_id: string;
  title: string;
  title_ar?: string | null;
  max_score: string;
  due_at?: string | null;
  is_published: boolean;
}

export interface MobileQuiz {
  id: string;
  course_id: string;
  title: string;
  max_attempts: number;
}

export interface MobileDiscussionThread {
  id: string;
  course_id: string;
  title: string;
  body?: string;
  is_pinned: boolean;
}

function unwrapData<T>(payload: unknown): T[] {
  if (Array.isArray(payload)) return payload as T[];
  if (payload && typeof payload === "object" && "data" in payload) {
    const inner = (payload as { data?: unknown }).data;
    if (Array.isArray(inner)) return inner as T[];
  }
  return [];
}

function unwrapObject<T>(payload: unknown): T {
  if (payload && typeof payload === "object" && "data" in payload) {
    return (payload as { data: T }).data;
  }
  return payload as T;
}

export async function fetchLearningCourses(): Promise<MobileCourse[]> {
  const res = await listLearningCourses({ client: api.client });
  if (res.error) throw new Error("Failed to load courses");
  return unwrapData<MobileCourse>(res.data);
}

export async function fetchCourseTree(
  courseId: string,
): Promise<MobileCourseTree> {
  const res = await getLearningCourseTree({
    client: api.client,
    path: { course_id: courseId },
  });
  if (res.error) throw new Error("Failed to load course tree");
  return unwrapObject<MobileCourseTree>(res.data);
}

export async function fetchCourseAssignments(
  courseId: string,
): Promise<MobileAssignment[]> {
  const res = await listLearningAssignments({
    client: api.client,
    path: { course_id: courseId },
  });
  if (res.error) throw new Error("Failed to load assignments");
  return unwrapData<MobileAssignment>(res.data);
}

export async function fetchCourseQuizzes(
  courseId: string,
): Promise<MobileQuiz[]> {
  const res = await listLearningQuizzes({
    client: api.client,
    path: { course_id: courseId },
  });
  if (res.error) throw new Error("Failed to load quizzes");
  return unwrapData<MobileQuiz>(res.data);
}

export async function fetchCourseDiscussions(
  courseId: string,
): Promise<MobileDiscussionThread[]> {
  const res = await listLearningDiscussions({
    client: api.client,
    path: { course_id: courseId },
  });
  if (res.error) throw new Error("Failed to load discussions");
  return unwrapData<MobileDiscussionThread>(res.data);
}

export async function upsertLessonProgress(
  lessonId: string,
  body: { student_id: string; course_id: string; progress_pct: number },
): Promise<void> {
  const res = await upsertLearningLessonProgress({
    client: api.client,
    path: { lesson_id: lessonId },
    body: body as never,
  });
  if (res.error) throw new Error("Failed to update lesson progress");
}

export async function submitAssignment(
  assignmentId: string,
  body: { student_id: string; text_body?: string },
): Promise<void> {
  const res = await submitLearningAssignment({
    client: api.client,
    path: { assignment_id: assignmentId },
    body: body as never,
  });
  if (res.error) throw new Error("Failed to submit assignment");
}

export async function startQuizAttempt(
  quizId: string,
  body: { student_id: string },
): Promise<{ id: string }> {
  const res = await startLearningQuizAttempt({
    client: api.client,
    path: { quiz_id: quizId },
    body: body as never,
  });
  if (res.error) throw new Error("Failed to start quiz attempt");
  return unwrapObject<{ id: string }>(res.data);
}

export async function submitQuizAttempt(
  attemptId: string,
  body: { answers: { question_id: string; answer: unknown }[] },
): Promise<{ total_score?: string | null; max_score?: string | null }> {
  const res = await submitLearningQuizAttempt({
    client: api.client,
    path: { attempt_id: attemptId },
    body: body as never,
  });
  if (res.error) throw new Error("Failed to submit quiz attempt");
  return unwrapObject<{
    total_score?: string | null;
    max_score?: string | null;
  }>(res.data);
}

export async function createDiscussionThread(
  courseId: string,
  body: { title: string; body: string },
): Promise<MobileDiscussionThread> {
  const res = await createLearningDiscussion({
    client: api.client,
    path: { course_id: courseId },
    body: body as never,
  });
  if (res.error) throw new Error("Failed to create discussion");
  return unwrapObject<MobileDiscussionThread>(res.data);
}

export async function createDiscussionPost(
  threadId: string,
  body: { body: string },
): Promise<void> {
  const res = await createLearningDiscussionPost({
    client: api.client,
    path: { thread_id: threadId },
    body: body as never,
  });
  if (res.error) throw new Error("Failed to post reply");
}
