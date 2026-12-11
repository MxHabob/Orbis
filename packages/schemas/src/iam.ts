import { z } from "zod";

export function createLoginInputSchema(messages: {
  identifierRequired: string;
  passwordRequired: string;
}) {
  return z.object({
    identifier: z.string().trim().min(1, messages.identifierRequired),
    password: z.string().min(1, messages.passwordRequired),
  });
}

export const loginInputSchema = createLoginInputSchema({
  identifierRequired: "Account is required.",
  passwordRequired: "Password is required.",
});

export type LoginInput = z.infer<typeof loginInputSchema>;

const nullableString = z.string().nullish();

export const effectiveContextSchema = z.object({
  effective_role: z.string().min(1),
  roles: z.array(z.string()),
  permissions: z.array(z.string()),
  active_period_id: nullableString,
  student_id: nullableString,
  dependents: z.array(
    z.object({
      student_id: z.string().min(1),
      full_name: z.string(),
      full_name_ar: nullableString,
      relationship: z.string(),
      is_primary_contact: z.boolean(),
      is_emergency_contact: z.boolean(),
      is_fee_payer: z.boolean(),
      current_grade_level: nullableString,
      current_section_name: nullableString,
    }),
  ),
  teaching_classes: z.array(
    z.object({
      section_id: z.string().min(1),
      name: z.string(),
      name_ar: nullableString,
      level: nullableString,
    }),
  ),
});

export const mfaChallengeFieldsSchema = z.object({
  mfa_token: z.string().trim().min(1),
  code: z.string().trim().min(1),
});
