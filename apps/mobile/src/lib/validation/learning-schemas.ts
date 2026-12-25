import { z } from "zod";

export const createLiveSessionSchema = z
  .object({
    title: z.string().trim().min(2),
    title_ar: z.string().trim().optional(),
    provider: z
      .enum([
        "livekit",
        "external_zoom",
        "external_meet",
        "external_jitsi",
        "external_url",
      ])
      .default("livekit"),
    external_join_url: z.string().trim().optional(),
    section_subject_id: z.string().optional(),
    student_media_mode: z
      .enum(["listen_only", "audio_only", "audio_video"])
      .default("listen_only"),
  })
  .refine(
    (d) => {
      if (d.provider === "livekit") return true;
      const url = d.external_join_url?.trim() ?? "";
      return url.startsWith("https://") || url.startsWith("http://");
    },
    {
      path: ["external_join_url"],
      message: "Valid http(s) URL is required",
    },
  );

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
