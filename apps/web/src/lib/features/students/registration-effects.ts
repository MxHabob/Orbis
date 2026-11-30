import type { AccountDto, FolderDto, ProvisionUserRequest } from "$lib/api";
import { api } from "$lib/api";
import * as m from "$lib/paraglide/messages";
import { orgContext } from "$lib/stores/org-context.svelte";

interface RegistrationArtifactOptions {
  accounts?: AccountDto[];
  accountListError?: string;
  studentFolder?: FolderDto;
}

export function getOrCreateStudentArchiveFolder(
  studentId: string,
  studentName: string,
): Promise<FolderDto> {
  return api.getOrCreateStudentFolder(studentId, studentName);
}

export async function ensureStudentRegistrationArtifacts(
  studentId: string,
  studentName: string,
  options: RegistrationArtifactOptions = {},
): Promise<{
  warnings: string[];
  studentFolder?: FolderDto;
  folderError?: string;
}> {
  const warnings: string[] = [];

  try {
    if (options.accountListError) throw new Error(options.accountListError);
    const accounts = options.accounts ?? (await api.listAccounts());
    const codeSuffix = studentId.replace(/-/g, "").toUpperCase();
    const existingCode = accounts.find((account) =>
      account.code.endsWith(`-STU-${codeSuffix}`),
    );
    if (!existingCode) {
      const receivables = accounts.find(
        (account) =>
          account.code === "1103" ||
          account.name.toLowerCase() === "accounts receivable" ||
          account.name_ar?.trim() === "الحسابات المدينة",
      );
      if (!receivables) {
        throw new Error(m.student_registration_receivables_missing());
      }

      await api.createSubAccount({
        parent_id: receivables.id,
        code: `${receivables.code}-STU-${codeSuffix}`,
        name: studentName,
        name_ar: studentName,
        entity_type: "student",
        entity_id: studentId,
        currency_code: orgContext.baseCurrency || receivables.currency,
      });
    }
  } catch (error) {
    warnings.push(error instanceof Error ? error.message : String(error));
  }

  return { warnings, studentFolder: options.studentFolder };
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
