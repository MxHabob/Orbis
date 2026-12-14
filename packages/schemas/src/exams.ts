import { z } from "zod";

export const controlPolicySchema = z.object({
  use_seating_numbers: z.boolean().default(true),
  use_secret_numbers: z.boolean().default(true),
  use_committees: z.boolean().default(true),
  require_grade_approval: z.boolean().default(true),
  allow_blind_grading: z.boolean().default(true),
  secret_scope: z.enum(["session", "schedule"]).default("schedule"),
  seating_ordering: z
    .enum(["alphabetical_ar", "alphabetical_en", "student_code", "custom"])
    .default("alphabetical_ar"),
  excluded_grade_level_ids: z.array(z.string()).default([]),
  excluded_section_ids: z.array(z.string()).default([]),
});

export const examSessionInputSchema = z
  .object({
    name: z.string().trim().optional(),
    name_ar: z.string().trim().min(1),
    session_type: z.enum([
      "final",
      "midterm",
      "quiz",
      "practical",
      "re_sit",
      "supplementary",
      "oral",
      "placement",
      "certification",
    ]),
    start_date: z
      .string()
      .trim()
      .min(1, "Start date is required")
      .date("Invalid date"),
    end_date: z
      .string()
      .trim()
      .min(1, "End date is required")
      .date("Invalid date"),
    period_id: z.string().trim().min(1),
    control_policy: controlPolicySchema.optional(),
  })
  .refine((value) => Boolean(value.name || value.name_ar), {
    path: ["name"],
    message: "Name is required",
  })
  .refine((value) => value.end_date >= value.start_date, {
    path: ["end_date"],
    message: "End date must be after start date",
  });

export const examSubjectInputSchema = z.object({
  session_id: z.string().trim().min(1),
  subject_id: z.string().trim().min(1),
  max_score: z.number().finite().positive(),
  duration_minutes: z.number().int().positive(),
  exam_type: z.enum(["written", "oral", "practical", "mixed"]),
});

export type ControlPolicyInput = z.infer<typeof controlPolicySchema>;
export type ExamSessionInput = z.infer<typeof examSessionInputSchema>;
export type ExamSubjectInput = z.infer<typeof examSubjectInputSchema>;
