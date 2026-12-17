import { z } from "zod";

export const createLiveSessionSchema = z.object({
  title: z.string().trim().min(2),
  title_ar: z.string().trim().optional(),
});

export const createDiscussionSchema = z.object({
  title: z.string().trim().min(2),
  body: z.string().trim().min(2),
});

export const replyDiscussionSchema = z.object({
  body: z.string().trim().min(1),
});

export const submitAssignmentSchema = z.object({
  textBody: z.string().trim().min(1),
});

export function extractZodErrors(
  error: z.ZodError,
  fallbackMessage: string,
): Record<string, string> {
  const fieldErrors: Record<string, string> = {};
  for (const issue of error.issues) {
    const key = String(issue.path[0] ?? "");
    if (key && !fieldErrors[key]) {
      fieldErrors[key] = fallbackMessage;
    }
  }
  return fieldErrors;
}
