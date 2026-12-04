import type { FolderDto, ProvisionUserRequest } from "$lib/api";
import { api } from "$lib/api";

export function getOrCreateStudentArchiveFolder(
  studentId: string,
  studentName: string,
): Promise<FolderDto> {
  return api.getOrCreateStudentFolder(studentId, studentName);
}

export async function provisionStudentLoginAccount(input: {
  studentId: string;
  fullNameAr: string;
  fullNameEn?: string;
  email?: string;
  phone?: string;
  groupIds?: string[];
  preferredUsername?: string;
}) {
  const request: ProvisionUserRequest = {
    student_id: input.studentId,
    actor_type: "student",
    full_name: input.fullNameEn?.trim() || input.fullNameAr.trim(),
    full_name_ar: input.fullNameAr.trim(),
    email: input.email?.trim() || undefined,
    phone: input.phone?.trim() || undefined,
    preferred_username: input.preferredUsername?.trim() || undefined,
    roles: ["student"],
    group_ids: input.groupIds ?? [],
    delivery_channel: input.email?.trim()
      ? "email"
      : input.phone?.trim()
        ? "sms"
        : "manual",
  };
  return api.provisionUser(request);
}
