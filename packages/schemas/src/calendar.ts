import { z } from "zod";

const optionalText = z.string().trim().optional();

export const createPeriodInputSchema = z
  .object({
    name: z.string().trim().min(1),
    name_ar: optionalText,
    code: optionalText,
    period_type: z.string().trim().min(1),
    parent_id: optionalText,
    assessment_scheme_id: optionalText,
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
  })
  .refine((value) => value.end_date >= value.start_date, {
    path: ["end_date"],
    message: "End date must be after start date",
  });

export const createYearInputSchema = z
  .object({
    name: z.string().trim().min(1),
    name_ar: optionalText,
    start_date: z.string().min(1),
    end_date: z.string().min(1),
    notes: optionalText,
  })
  .refine((value) => value.end_date >= value.start_date, {
    path: ["end_date"],
    message: "End date must be after start date",
  });

export type CreateYearInput = z.infer<typeof createYearInputSchema>;
export type CreatePeriodInput = z.infer<typeof createPeriodInputSchema>;
