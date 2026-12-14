import { normalizeRegistrationFieldKey } from "$lib/features/students/registration-fields";
import * as m from "$lib/paraglide/messages";
import type { BulkImportProfile, BulkProfileId } from "./types";

const profileNames: Record<BulkProfileId, () => string> = {
  students: m.bulk_entry_profile_students,
  employees: m.bulk_entry_profile_employees,
  grades: m.bulk_entry_profile_grades,
  subjects: m.bulk_entry_profile_subjects,
  "teacher-subjects": m.bulk_entry_profile_teacher_subjects,
};

const columnHeaders: Record<BulkProfileId, Record<string, () => string>> = {
  students: {
    full_name_ar: m.bulk_entry_student_header_first_name_ar,
    full_name_en: m.bulk_entry_student_header_first_name,
    place_of_birth: m.bulk_entry_localized_place_of_birth,
    nationality: m.bulk_entry_localized_nationality,
    passport_number: m.bulk_entry_localized_passport_number,
    blood_type: m.bulk_entry_localized_blood_type,
    study_mode: m.bulk_entry_localized_study_mode,
    address: m.bulk_entry_localized_address,
    medical_notes: m.bulk_entry_localized_medical_notes,
    special_needs_notes: m.bulk_entry_localized_special_needs,
    create_login_account: m.bulk_entry_employee_header_provision_user,
    user_group_names: m.bulk_entry_user_groups_header,
    national_id: m.bulk_entry_student_header_national_id,
    gender: m.bulk_entry_header_gender,
    birth_date: m.bulk_entry_student_header_birth_date,
    student_number: m.bulk_entry_student_header_student_number,
    class_name: m.bulk_entry_student_header_class_name,
    phone: m.bulk_entry_header_phone,
    email: m.bulk_entry_header_email,
    guardian_name: m.bulk_entry_student_header_guardian_name,
    guardian_phone: m.bulk_entry_student_header_guardian_phone,
    guardian_relationship: m.bulk_entry_student_header_guardian_relationship,
  },
  employees: {
    full_name_ar: m.bulk_entry_employee_header_first_name_ar,
    full_name_en: m.bulk_entry_localized_full_name_english,
    national_id: m.bulk_entry_employee_header_national_id,
    gender: m.bulk_entry_header_gender,
    employee_type: m.bulk_entry_employee_header_employee_type,
    job_title: m.bulk_entry_employee_header_job_title,
    department: m.bulk_entry_employee_header_department,
    hire_date: m.bulk_entry_employee_header_hire_date,
    employment_type: m.bulk_entry_employee_header_employment_type,
    phone: m.bulk_entry_header_phone,
    email: m.bulk_entry_header_email,
    provision_user: m.bulk_entry_employee_header_provision_user,
    user_group_name: m.bulk_entry_employee_header_user_group,
  },
  subjects: {
    code: m.bulk_entry_subject_header_code,
    name_ar: m.bulk_entry_subject_header_name_ar,
    name: m.bulk_entry_subject_header_name,
    subject_type: m.bulk_entry_subject_header_type,
    credit_hours: m.bulk_entry_subject_header_credit_hours,
    is_core: m.bulk_entry_subject_header_is_core,
    is_elective: m.bulk_entry_subject_header_is_elective,
    is_lab_required: m.bulk_entry_subject_header_is_lab_required,
    description: m.bulk_entry_subject_header_description,
  },
  "teacher-subjects": {
    class_code: m.bulk_entry_localized_class_code,
    academic_period_code: m.bulk_entry_localized_academic_period_code,
    subject_code: m.bulk_entry_localized_subject_code,
    teacher_code: m.bulk_entry_localized_teacher_code,
    weekly_hours: m.bulk_entry_localized_weekly_hours,
  },
  grades: {
    student_id: m.bulk_entry_grade_header_student_id,
    student_name: m.bulk_entry_grade_header_student_name,
    period_id: m.bulk_entry_grade_header_period_id,
    section_subject_id: m.bulk_entry_grade_header_section_subject_id,
    component_code: m.bulk_entry_grade_header_component_id,
    score: m.bulk_entry_grade_header_score,
    max_score: m.bulk_entry_grade_header_max_score,
    is_excused: m.bulk_entry_grade_header_is_excused,
    notes: m.bulk_entry_grade_header_notes,
  },
};

const gridHeaders: Record<string, () => string> = {
  __idx: m.bulk_entry_grid_row_number,
  status: m.bulk_entry_grid_status,
};

const gridEnumLabels: Record<string, () => string> = {
  "gender:male": m.bulk_entry_enum_gender_male,
  "gender:female": m.bulk_entry_enum_gender_female,
};

export function getBulkEntryProfileName(profileId: BulkProfileId): string {
  return profileNames[profileId]();
}

export function getBulkEntryColumnHeader(
  profileId: BulkProfileId,
  columnId: string,
  fallback: string,
  required?: boolean,
): string {
  const header = columnHeaders[profileId][columnId]?.() ?? fallback;
  if (required === undefined) return header;
  return `${header.replace(/\*$/, "")}${required ? "*" : ""}`;
}

export function getBulkEntryGridColumns<T>(
  profile: BulkImportProfile<T, any>,
  registrationFields?: Record<string, { active: boolean; required: boolean }>,
): BulkImportProfile<T, any>["gridColumns"] {
  return profile.gridColumns
    .filter((column) => {
      if (profile.id !== "students" || !column.id || !registrationFields)
        return true;
      if (column.id === "full_name_ar" || column.id === "class_name")
        return true;
      return (
        registrationFields[normalizeRegistrationFieldKey(column.id)]?.active !==
        false
      );
    })
    .map((column) => {
      const policy = column.id
        ? registrationFields?.[normalizeRegistrationFieldKey(column.id)]
        : undefined;
      const header =
        (column.id
          ? getBulkEntryColumnHeader(
              profile.id,
              column.id,
              column.header ?? "",
              policy?.required,
            )
          : undefined) ??
        (column.id ? gridHeaders[column.id]?.() : undefined) ??
        column.header;
      const options = column.options?.map((option) => ({
        ...option,
        label:
          gridEnumLabels[`${column.id}:${String(option.value)}`]?.() ??
          option.label,
      }));
      return { ...column, header, ...(options ? { options } : {}) };
    });
}
