import { z } from "zod";

const optionalText = z.preprocess(
  (value) => (typeof value === "string" && value.trim() === "" ? null : value),
  z.string().trim().nullable().optional(),
);

export const userCreateInputSchema = z.object({
  full_name: z.string().trim().min(1).max(150),
  name_ar: optionalText,
  email: z.string().trim().email(),
  password: z.string().min(8).max(128),
  primary_role: z.enum(["admin", "teacher", "parent", "student", "staff"]),
  sex: z.enum(["male", "female"]).nullable().optional(),
  phone: z.preprocess(
    (value) =>
      typeof value === "string" && value.trim() === "" ? null : value,
    z
      .string()
      .trim()
      .regex(/^\+?[0-9]{7,15}$/)
      .nullable()
      .optional(),
  ),
  national_id: z.preprocess(
    (value) =>
      typeof value === "string" && value.trim() === "" ? null : value,
    z
      .string()
      .trim()
      .regex(/^[0-9]{7,15}$/)
      .nullable()
      .optional(),
  ),
  date_of_birth: optionalText,
  address: optionalText,
});

export type UserCreateInput = z.infer<typeof userCreateInputSchema>;

export const personFormInputSchema = z.object({
  nameAr: z.string().trim().min(1),
  nameEn: z.string(),
  displayName: z.string(),
  gender: z.string(),
  birthDate: z.string(),
  nationalId: z.string(),
  passportNumber: z.string(),
  nationality: z.string(),
  placeOfBirth: z.string(),
  bloodType: z.string(),
  maritalStatus: z.string(),
  phone: z.string(),
  email: z
    .string()
    .refine(
      (v) => !v.trim() || /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(v.trim()),
      "Invalid email address",
    ),
  address: z.string(),
  medicalNotes: z.string(),
  specialNeedsNotes: z.string(),
});

export type PersonFormInput = z.infer<typeof personFormInputSchema>;
