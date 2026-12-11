<!-- Margins standardized per UI fix (2026-11-30) -->
<!--
  @component RegistrationSettingsForm
  Next-Generation 2026 ERP Admission & Registration Policy Center.
  Features:
  - Interactive Student Number Token Pattern Builder with live sample chip preview.
  - Institutional Admission Governance & Capacity limits.
  - AddDocumentRequirementSheet integration for dynamic per-class/grade document requirements.
  - Dynamic Application Form Fields Matrix.
  - SettingsBottomBar with zero-latency dirty detection.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { onMount, untrack } from "svelte";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Switch } from "@orbis/ui/switch";
import { Badge } from "@orbis/ui/badge";
import {
  Card,
  CardHeader,
  CardTitle,
  CardContent,
  CardAction,
} from "@orbis/ui/card";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import {
  OrbisGrid,
  type OrbisColumnDef,
  type GridActionEvent,
  type ActionItem,
} from "@orbis/svelte-grid";
import { Tabs, TabsList, TabsTrigger, TabsContent } from "@orbis/ui/tabs";
import {
  AdjustmentsHorizontal,
  CheckCircle,
  DocumentCheck,
  Plus,
  Trash,
  UserBadgeCheck,
  Funnel,
} from "@orbis/icons";
import { toast } from "@orbis/ui";
import { l } from "$lib/core/i18n";
import { api, type ClassDto, type DocumentRequirementDto } from "$lib/api";
import { SectionSelect } from "$lib/features/academics";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import AddDocumentRequirementSheet from "./add-document-requirement-sheet.svelte";

let { org, isSaving, onsave } = $props<{
  org: any;
  isSaving: boolean;
  onsave: (registrationConfig: any) => Promise<boolean>;
}>();

// Required Documents Interface
interface DocItem {
  id: string;
  code: string;
  nameAr: string;
  nameEn: string;
  isRequired: boolean;
  blocksEnrollment: boolean;
  gradeLevelId?: string; // specific class/grade ID or undefined for all
  condition: string;
  description?: string;
}

// Application Form Fields Configuration Interface & Defaults
interface FieldConfig {
  key: string;
  nameAr?: string;
  nameEn?: string;
  label?: () => string;
  isActive: boolean;
  isRequired: boolean;
  preventDuplicate: boolean;
  supportsDuplicate: boolean;
}

const passportField: FieldConfig = {
  key: "passport_number",
  label: m.common_form_passport_number,
  nameAr: m.common_form_passport_number({}, { locale: "ar" }),
  nameEn: m.common_form_passport_number({}, { locale: "en" }),
  isActive: true,
  isRequired: false,
  preventDuplicate: false,
  supportsDuplicate: false,
};

const defaultFormFields: FieldConfig[] = [
  {
    key: "national_id",
    label: m.common_form_doc_national_id,
    isActive: true,
    isRequired: true,
    preventDuplicate: true,
    supportsDuplicate: true,
  },
  passportField,
  {
    key: "phone",
    label: m.common_form_student_phone,
    isActive: true,
    isRequired: true,
    preventDuplicate: false,
    supportsDuplicate: true,
  },
  {
    key: "email",
    label: m.common_form_student_email,
    isActive: true,
    isRequired: false,
    preventDuplicate: false,
    supportsDuplicate: true,
  },
  {
    key: "birth_date",
    label: m.registration_field_birth_date,
    isActive: true,
    isRequired: true,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
  {
    key: "sex",
    label: m.common_form_sex,
    isActive: true,
    isRequired: true,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
  {
    key: "nationality",
    label: m.common_form_nationality,
    isActive: true,
    isRequired: true,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
  {
    key: "address",
    label: m.common_form_address,
    isActive: true,
    isRequired: false,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
  {
    key: "place_of_birth",
    label: m.common_form_place_of_birth,
    isActive: true,
    isRequired: false,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
  {
    key: "blood_type",
    label: m.registration_field_blood_type,
    isActive: true,
    isRequired: false,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
  {
    key: "emergency_contact",
    label: m.common_form_guardian_role_emergency,
    isActive: true,
    isRequired: true,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
  {
    key: "medical_notes",
    label: m.registration_field_medical_notes,
    isActive: true,
    isRequired: false,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
  {
    key: "previous_school",
    label: m.common_form_previous_school,
    isActive: true,
    isRequired: false,
    preventDuplicate: false,
    supportsDuplicate: false,
  },
];

function parseFormFields(fields: unknown): FieldConfig[] {
  const formFields: FieldConfig[] =
    Array.isArray(fields) && fields.length > 0
      ? fields.map(
          (f: any): FieldConfig => ({
            key: f.key === "passportNumber" ? passportField.key : f.key,
            nameAr: f.name_ar || f.nameAr || f.name,
            nameEn: f.name_en || f.nameEn || f.key,
            isActive:
              f.is_active !== undefined
                ? Boolean(f.is_active)
                : (f.isActive ?? true),
            isRequired:
              f.is_required !== undefined
                ? Boolean(f.is_required)
                : (f.isRequired ?? false),
            preventDuplicate:
              f.prevent_duplicate !== undefined
                ? Boolean(f.prevent_duplicate)
                : (f.preventDuplicate ?? false),
            supportsDuplicate:
              f.supports_duplicate !== undefined
                ? Boolean(f.supports_duplicate)
                : (f.supportsDuplicate ?? true),
          }),
        )
      : [...defaultFormFields];
  const passportIndex = formFields.findIndex(
    (field) => field.key === passportField.key,
  );
  if (passportIndex >= 0) {
    const saved = formFields[passportIndex];
    formFields[passportIndex] = {
      ...passportField,
      nameAr: saved.nameAr || passportField.nameAr,
      nameEn: saved.nameEn || passportField.nameEn,
      isActive: saved.isActive,
      isRequired: saved.isRequired,
    };
  } else {
    const nationalIdIndex = formFields.findIndex(
      (field) => field.key === "national_id",
    );
    formFields.splice(nationalIdIndex + 1, 0, passportField);
  }
  return formFields;
}

function parseOrgRegistration(rawOrg: any) {
  let settingsObj: any = {};
  try {
    settingsObj =
      typeof rawOrg?.settings === "string"
        ? JSON.parse(rawOrg.settings)
        : rawOrg?.settings || {};
  } catch {
    settingsObj = {};
  }

  const adm =
    settingsObj.admission ||
    settingsObj.registration ||
    settingsObj.registration_config ||
    {};
  const enr = settingsObj.enrollment || {};
  const num = adm.numbering || {};
  const pol = adm.policy || adm.policy_settings || adm;
  const fields = adm.fields || adm.form_fields_list || adm.formFieldsList || [];
  const formFields = parseFormFields(fields);
  const sortCriteria = settingsObj.student_sort?.then_by || [];

  return {
    institutionType: adm.institution_type || "school",
    studentNumberPrefix: num.prefix || adm.student_number_prefix || "STU",
    studentNumberYearFormat:
      num.year_format === "full"
        ? "YEAR"
        : num.year_format === "short"
          ? "YEAR2"
          : num.year_format === "none"
            ? "NONE"
            : adm.student_number_year_format || "YEAR",
    studentNumberDigits: num.sequence_digits
      ? Number(num.sequence_digits)
      : adm.student_number_digits
        ? Number(adm.student_number_digits)
        : 4,
    registrationEnabled:
      enr.registration_enabled !== undefined
        ? Boolean(enr.registration_enabled)
        : true,
    requiresApproval:
      enr.require_admin_approval !== undefined
        ? Boolean(enr.require_admin_approval)
        : pol.requires_approval !== undefined
          ? Boolean(pol.requires_approval)
          : true,
    allowWaitlist:
      enr.allow_waitlist !== undefined
        ? Boolean(enr.allow_waitlist)
        : pol.allow_waitlist !== undefined
          ? Boolean(pol.allow_waitlist)
          : true,
    siblingPriorityEnabled:
      enr.sibling_priority_enabled !== undefined
        ? Boolean(enr.sibling_priority_enabled)
        : pol.sibling_priority_enabled !== undefined
          ? Boolean(pol.sibling_priority_enabled)
          : true,
    allowLateEnrollment:
      enr.allow_late_enrollment !== undefined
        ? Boolean(enr.allow_late_enrollment)
        : pol.allow_late_enrollment !== undefined
          ? Boolean(pol.allow_late_enrollment)
          : false,
    allowNoGuardian:
      pol.allow_no_guardian !== undefined
        ? Boolean(pol.allow_no_guardian)
        : false,
    allowDuplicateNationalId:
      pol.allow_duplicate_national_id !== undefined
        ? Boolean(pol.allow_duplicate_national_id)
        : false,
    preventDuplicateFullName:
      pol.prevent_duplicate_full_name !== undefined
        ? Boolean(pol.prevent_duplicate_full_name)
        : true,
    autoAssignFees:
      pol.auto_assign_fees !== undefined ? Boolean(pol.auto_assign_fees) : true,
    maxClassCapacity: enr.max_class_size_default
      ? Number(enr.max_class_size_default)
      : pol.max_class_capacity
        ? Number(pol.max_class_capacity)
        : 30,
    studentSortField: settingsObj.student_sort?.field || "student_number",
    studentSortDirection: settingsObj.student_sort?.direction || "asc",
    studentSortThenBy1Field: sortCriteria[0]?.field || "none",
    studentSortThenBy1Direction: sortCriteria[0]?.direction || "asc",
    studentSortThenBy2Field: sortCriteria[1]?.field || "none",
    studentSortThenBy2Direction: sortCriteria[1]?.direction || "asc",
    requiredDocuments: Array.isArray(adm.required_documents_list)
      ? adm.required_documents_list
      : [],
    formFields,
  };
}

const parsed = untrack(() => parseOrgRegistration(org));

// Editable Form State
let institutionType = $state<string>(parsed.institutionType);
let studentNumberPrefix = $state<string>(parsed.studentNumberPrefix);
let studentNumberYearFormat = $state<string>(parsed.studentNumberYearFormat);
let studentNumberDigits = $state<number>(parsed.studentNumberDigits);
let registrationEnabled = $state<boolean>(parsed.registrationEnabled);
let requiresApproval = $state<boolean>(parsed.requiresApproval);
let allowWaitlist = $state<boolean>(parsed.allowWaitlist);
let siblingPriorityEnabled = $state<boolean>(parsed.siblingPriorityEnabled);
let allowLateEnrollment = $state<boolean>(parsed.allowLateEnrollment);
let allowNoGuardian = $state<boolean>(parsed.allowNoGuardian);
let allowDuplicateNationalId = $state<boolean>(parsed.allowDuplicateNationalId);
let preventDuplicateFullName = $state<boolean>(parsed.preventDuplicateFullName);
let autoAssignFees = $state<boolean>(parsed.autoAssignFees);
let maxClassCapacity = $state<number>(parsed.maxClassCapacity);
let studentSortField = $state<string>(parsed.studentSortField);
let studentSortDirection = $state<string>(parsed.studentSortDirection);
let studentSortThenBy1Field = $state<string>(parsed.studentSortThenBy1Field);
let studentSortThenBy1Direction = $state<string>(
  parsed.studentSortThenBy1Direction,
);
let studentSortThenBy2Field = $state<string>(parsed.studentSortThenBy2Field);
let studentSortThenBy2Direction = $state<string>(
  parsed.studentSortThenBy2Direction,
);
let requiredDocuments = $state<DocItem[]>(
  JSON.parse(JSON.stringify(parsed.requiredDocuments)),
);
let formFields = $state<FieldConfig[]>(
  parsed.formFields.map((field) => ({ ...field })),
);

// Database Classes & Sheet State
let dbClasses = $state<ClassDto[]>([]);
let isAddDocSheetOpen = $state(false);
let selectedClassFilter = $state<string>("all");

// Active Tab
let activeTab = $state<"policies" | "documents" | "fields" | "sorting">(
  "policies",
);

// Initial state snapshot for dirty checking
let initialState = $state({
  institutionType: parsed.institutionType,
  studentNumberPrefix: parsed.studentNumberPrefix,
  studentNumberYearFormat: parsed.studentNumberYearFormat,
  studentNumberDigits: parsed.studentNumberDigits,
  registrationEnabled: parsed.registrationEnabled,
  requiresApproval: parsed.requiresApproval,
  allowWaitlist: parsed.allowWaitlist,
  siblingPriorityEnabled: parsed.siblingPriorityEnabled,
  allowLateEnrollment: parsed.allowLateEnrollment,
  allowNoGuardian: parsed.allowNoGuardian,
  allowDuplicateNationalId: parsed.allowDuplicateNationalId,
  preventDuplicateFullName: parsed.preventDuplicateFullName,
  autoAssignFees: parsed.autoAssignFees,
  maxClassCapacity: parsed.maxClassCapacity,
  studentSortField: parsed.studentSortField,
  studentSortDirection: parsed.studentSortDirection,
  studentSortThenBy1Field: parsed.studentSortThenBy1Field,
  studentSortThenBy1Direction: parsed.studentSortThenBy1Direction,
  studentSortThenBy2Field: parsed.studentSortThenBy2Field,
  studentSortThenBy2Direction: parsed.studentSortThenBy2Direction,
  requiredDocuments: JSON.parse(JSON.stringify(parsed.requiredDocuments)),
  formFields: parsed.formFields.map((field) => ({ ...field })),
});

function syncInitialState() {
  initialState = {
    institutionType,
    studentNumberPrefix,
    studentNumberYearFormat,
    studentNumberDigits,
    registrationEnabled,
    requiresApproval,
    allowWaitlist,
    siblingPriorityEnabled,
    allowLateEnrollment,
    allowNoGuardian,
    allowDuplicateNationalId,
    preventDuplicateFullName,
    autoAssignFees,
    maxClassCapacity,
    studentSortField,
    studentSortDirection,
    studentSortThenBy1Field,
    studentSortThenBy1Direction,
    studentSortThenBy2Field,
    studentSortThenBy2Direction,
    requiredDocuments: JSON.parse(JSON.stringify(requiredDocuments)),
    formFields: formFields.map((field) => ({ ...field })),
  };
}

const isDirty = $derived.by(() => {
  return (
    institutionType !== initialState.institutionType ||
    studentNumberPrefix !== initialState.studentNumberPrefix ||
    studentNumberYearFormat !== initialState.studentNumberYearFormat ||
    studentNumberDigits !== initialState.studentNumberDigits ||
    registrationEnabled !== initialState.registrationEnabled ||
    requiresApproval !== initialState.requiresApproval ||
    allowWaitlist !== initialState.allowWaitlist ||
    siblingPriorityEnabled !== initialState.siblingPriorityEnabled ||
    allowLateEnrollment !== initialState.allowLateEnrollment ||
    allowNoGuardian !== initialState.allowNoGuardian ||
    allowDuplicateNationalId !== initialState.allowDuplicateNationalId ||
    preventDuplicateFullName !== initialState.preventDuplicateFullName ||
    autoAssignFees !== initialState.autoAssignFees ||
    maxClassCapacity !== initialState.maxClassCapacity ||
    studentSortField !== initialState.studentSortField ||
    studentSortDirection !== initialState.studentSortDirection ||
    studentSortThenBy1Field !== initialState.studentSortThenBy1Field ||
    studentSortThenBy1Direction !== initialState.studentSortThenBy1Direction ||
    studentSortThenBy2Field !== initialState.studentSortThenBy2Field ||
    studentSortThenBy2Direction !== initialState.studentSortThenBy2Direction ||
    JSON.stringify(requiredDocuments) !==
      JSON.stringify(initialState.requiredDocuments) ||
    JSON.stringify(formFields) !== JSON.stringify(initialState.formFields)
  );
});

onMount(async () => {
  try {
    const [backendReqs, classesList, currentSettings] = await Promise.all([
      api.listDocumentRequirements().catch(() => []),
      api.listSections().catch(() => []),
      api.getSettings().catch(() => null),
    ]);

    if (classesList && Array.isArray(classesList)) {
      dbClasses = classesList;
    }

    if (currentSettings) {
      if (currentSettings.student_sort) {
        studentSortField =
          currentSettings.student_sort.field || "student_number";
        studentSortDirection = currentSettings.student_sort.direction || "asc";
        studentSortThenBy1Field =
          currentSettings.student_sort.then_by?.[0]?.field || "none";
        studentSortThenBy1Direction =
          currentSettings.student_sort.then_by?.[0]?.direction || "asc";
        studentSortThenBy2Field =
          currentSettings.student_sort.then_by?.[1]?.field || "none";
        studentSortThenBy2Direction =
          currentSettings.student_sort.then_by?.[1]?.direction || "asc";
      }
      if (currentSettings.enrollment) {
        const e = currentSettings.enrollment;
        if (e.registration_enabled !== undefined)
          registrationEnabled = Boolean(e.registration_enabled);
        if (e.require_admin_approval !== undefined)
          requiresApproval = Boolean(e.require_admin_approval);
        if (e.allow_waitlist !== undefined)
          allowWaitlist = Boolean(e.allow_waitlist);
        if (e.sibling_priority_enabled !== undefined)
          siblingPriorityEnabled = Boolean(e.sibling_priority_enabled);
        if (e.max_class_size_default !== undefined)
          maxClassCapacity = Number(e.max_class_size_default);
        if (e.allow_late_enrollment !== undefined)
          allowLateEnrollment = Boolean(e.allow_late_enrollment);
      }
      if (currentSettings.admission) {
        const a = currentSettings.admission;
        if (
          a.fields &&
          JSON.stringify(formFields) === JSON.stringify(initialState.formFields)
        ) {
          formFields = parseFormFields(a.fields);
        }
        if (a.numbering?.prefix) studentNumberPrefix = a.numbering.prefix;
        if (a.numbering?.sequence_digits)
          studentNumberDigits = Number(a.numbering.sequence_digits);
        if (a.numbering?.year_format) {
          studentNumberYearFormat =
            a.numbering.year_format === "full"
              ? "YEAR"
              : a.numbering.year_format === "short"
                ? "YEAR2"
                : "NONE";
        }
        if (a.policy) {
          if (a.policy.requires_approval !== undefined)
            requiresApproval = Boolean(a.policy.requires_approval);
          if (a.policy.allow_no_guardian !== undefined)
            allowNoGuardian = Boolean(a.policy.allow_no_guardian);
          if (a.policy.allow_duplicate_national_id !== undefined)
            allowDuplicateNationalId = Boolean(
              a.policy.allow_duplicate_national_id,
            );
          if (a.policy.prevent_duplicate_full_name !== undefined)
            preventDuplicateFullName = Boolean(
              a.policy.prevent_duplicate_full_name,
            );
          if (a.policy.auto_assign_fees !== undefined)
            autoAssignFees = Boolean(a.policy.auto_assign_fees);
          if (a.policy.max_class_capacity !== undefined)
            maxClassCapacity = Number(a.policy.max_class_capacity);
          if (a.policy.allow_waitlist !== undefined)
            allowWaitlist = Boolean(a.policy.allow_waitlist);
          if (a.policy.sibling_priority_enabled !== undefined)
            siblingPriorityEnabled = Boolean(a.policy.sibling_priority_enabled);
          if (a.policy.allow_late_enrollment !== undefined)
            allowLateEnrollment = Boolean(a.policy.allow_late_enrollment);
        }
      }
    }

    if (backendReqs && backendReqs.length > 0) {
      const mapped: DocItem[] = backendReqs.map(
        (r: DocumentRequirementDto) => ({
          id: r.id,
          code: r.code,
          nameAr: r.name_ar || r.name_en || r.code,
          nameEn: r.name_en || r.name_ar || r.code,
          isRequired: r.is_mandatory,
          blocksEnrollment: r.blocks_enrollment,
          gradeLevelId: r.target_id || undefined,
          condition: r.condition || "all_students",
        }),
      );
      requiredDocuments = mapped;
    }
    syncInitialState();
  } catch (err) {
    console.error("Failed to load registration requirements data:", err);
  }
});

function resetToInitial() {
  institutionType = initialState.institutionType;
  studentNumberPrefix = initialState.studentNumberPrefix;
  studentNumberYearFormat = initialState.studentNumberYearFormat;
  studentNumberDigits = initialState.studentNumberDigits;
  registrationEnabled = initialState.registrationEnabled;
  requiresApproval = initialState.requiresApproval;
  allowWaitlist = initialState.allowWaitlist;
  siblingPriorityEnabled = initialState.siblingPriorityEnabled;
  allowLateEnrollment = initialState.allowLateEnrollment;
  allowNoGuardian = initialState.allowNoGuardian;
  allowDuplicateNationalId = initialState.allowDuplicateNationalId;
  preventDuplicateFullName = initialState.preventDuplicateFullName;
  autoAssignFees = initialState.autoAssignFees;
  maxClassCapacity = initialState.maxClassCapacity;
  studentSortField = initialState.studentSortField;
  studentSortDirection = initialState.studentSortDirection;
  studentSortThenBy1Field = initialState.studentSortThenBy1Field;
  studentSortThenBy1Direction = initialState.studentSortThenBy1Direction;
  studentSortThenBy2Field = initialState.studentSortThenBy2Field;
  studentSortThenBy2Direction = initialState.studentSortThenBy2Direction;
  requiredDocuments = JSON.parse(
    JSON.stringify(initialState.requiredDocuments),
  );
  formFields = initialState.formFields.map((field) => ({ ...field }));
}

const studentSortFields = [
  "student_number",
  "name",
  "status",
  "admitted_at",
  "created_at",
  "birth_date",
  "gender",
  "section",
];

function studentSortFieldLabel(field: string) {
  switch (field) {
    case "name":
      return m.settings_student_sort_name();
    case "status":
      return m.settings_student_sort_status();
    case "admitted_at":
      return m.settings_student_sort_admitted_at();
    case "created_at":
      return m.settings_student_sort_created_at();
    case "birth_date":
      return m.settings_student_sort_birth_date();
    case "gender":
      return m.settings_student_sort_gender();
    case "section":
      return m.settings_student_sort_section();
    default:
      return m.settings_student_sort_student_number();
  }
}

function setPrimarySortField(value: string | undefined) {
  studentSortField = value ?? "student_number";
  if (studentSortThenBy1Field === studentSortField)
    studentSortThenBy1Field = "none";
  if (studentSortThenBy2Field === studentSortField)
    studentSortThenBy2Field = "none";
}

function setSecondarySortField(value: string | undefined) {
  studentSortThenBy1Field = value ?? "none";
  if (studentSortThenBy1Field === studentSortThenBy2Field)
    studentSortThenBy2Field = "none";
}

// Generated ID Preview
const studentNumberPreview = $derived.by(() => {
  const year = new Date().getFullYear();
  const yearStr =
    studentNumberYearFormat === "YEAR"
      ? `${year}-`
      : studentNumberYearFormat === "YEAR2"
        ? `${String(year).slice(2)}-`
        : "";
  const seq = "1".padStart(studentNumberDigits, "0");
  return `${studentNumberPrefix}-${yearStr}${seq}`;
});

// Filtered Documents
const filteredDocuments = $derived.by(() => {
  if (selectedClassFilter === "all" || !selectedClassFilter)
    return requiredDocuments;
  return requiredDocuments.filter(
    (d) => d.gradeLevelId === selectedClassFilter || !d.gradeLevelId,
  );
});

function handleRequirementCreated(created: DocumentRequirementDto) {
  const item: DocItem = {
    id: created.id,
    code: created.code,
    nameAr: created.name_ar || created.name_en || created.code,
    nameEn: created.name_en || created.name_ar || created.code,
    isRequired: created.is_mandatory,
    blocksEnrollment: created.blocks_enrollment,
    gradeLevelId: created.target_id || undefined,
    condition: created.condition || "all_students",
  };
  requiredDocuments = [...requiredDocuments, item];
}

// Remove document
async function removeDocument(doc: DocItem) {
  if (doc.id && !doc.id.startsWith("doc_")) {
    try {
      await api.deleteDocumentRequirement(doc.id).catch(() => null);
    } catch (err) {
      console.warn("Backend requirement deletion skipped:", err);
    }
  }
  requiredDocuments = requiredDocuments.filter(
    (d) => d.id !== doc.id && d.code !== doc.code,
  );
}

// ── OrbisGrid Source & Columns for Document Requirements Studio ──
const documentActions: ActionItem[] = [
  {
    id: "toggle-mandatory",
    label: m.ui_copy_toggle_mandatory_5b28c7c2(),
    icon: "CheckCircle",
    secondary: true,
  },
  {
    id: "toggle-blocks",
    label: m.ui_copy_toggle_blocks_9f3655f1(),
    icon: "Lock",
    secondary: true,
  },
  {
    id: "delete",
    label: m.common_action_delete(),
    icon: "Trash2",
    variant: "destructive",
    secondary: true,
  },
];

const docGridSource = $derived(
  filteredDocuments.map((doc, idx) => {
    const mappedClass = dbClasses.find(
      (c) => String(c.id) === doc.gradeLevelId,
    );
    return {
      ...doc,
      __idx: idx + 1,
      doc_name: l(doc.nameAr, doc.nameEn),
      class_name: mappedClass
        ? mappedClass.name || mappedClass.level
        : m.ui_copy_all_classes_c890049c(),
      condition_label:
        doc.condition === "all_students"
          ? m.ui_copy_all_students_be94120b()
          : doc.condition === "non_national_only"
            ? m.ui_copy_expats_only_714a26ad()
            : doc.condition === "transfer_students_only"
              ? m.ui_copy_transfers_452455ee()
              : doc.condition === "special_needs_only"
                ? m.ui_copy_special_needs_5315c628()
                : doc.condition,
      is_required_display: doc.isRequired
        ? m.ui_copy_mandatory_5ceed842()
        : m.ui_onboarding_progress_optional(),
      blocks_display: doc.blocksEnrollment
        ? m.ui_copy_blocks_1362af09()
        : m.ui_copy_no_block_8cdb8971(),
    };
  }),
);

const docGridColumns = $derived<OrbisColumnDef[]>([
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    minWidth: 48,
    flex: 0,
    pin: "left",
    readonly: true,
    align: "center",
  },
  {
    id: "doc_name",
    prop: "doc_name",
    header: m.ui_copy_document_title_12e6b59a(),
    name: m.ui_copy_document_title_12e6b59a(),
    width: 220,
    minWidth: 180,
    flex: 1,
    readonly: true,
    cellClass: "font-semibold",
  },
  {
    id: "code",
    prop: "code",
    header: m.settings_units_column_code(),
    name: m.settings_units_column_code(),
    width: 120,
    minWidth: 100,
    flex: 0,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "class_name",
    prop: "class_name",
    header: m.ui_copy_class_grade_fe0bb7cd(),
    name: m.ui_copy_class_grade_fe0bb7cd(),
    width: 150,
    minWidth: 120,
    flex: 0,
    readonly: true,
  },
  {
    id: "condition_label",
    prop: "condition_label",
    header: m.ui_copy_condition_401a3f12(),
    name: m.ui_copy_condition_401a3f12(),
    width: 130,
    minWidth: 110,
    flex: 0,
    readonly: true,
  },
  {
    id: "is_required_display",
    prop: "is_required_display",
    header: m.ui_copy_mandatory_d1edb458(),
    name: m.ui_copy_mandatory_d1edb458(),
    width: 115,
    minWidth: 100,
    flex: 0,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "blocks_display",
    prop: "blocks_display",
    header: m.ui_copy_blocks_d807c44d(),
    name: m.ui_copy_blocks_d807c44d(),
    width: 115,
    minWidth: 100,
    flex: 0,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "actions",
    prop: "actions",
    header: m.ui_copy_actions_c48127a5(),
    name: m.ui_copy_actions_c48127a5(),
    width: 72,
    minWidth: 72,
    flex: 0,
    type: "action",
    align: "center",
    readonly: true,
    meta: { items: documentActions },
  },
]);

function handleDocGridAction(event: GridActionEvent) {
  const row = event.row as unknown as DocItem;
  if (!row) return;

  if (event.actionId === "toggle-mandatory") {
    requiredDocuments = requiredDocuments.map((d) =>
      d.id === row.id || d.code === row.code
        ? { ...d, isRequired: !d.isRequired }
        : d,
    );
  } else if (event.actionId === "toggle-blocks") {
    requiredDocuments = requiredDocuments.map((d) =>
      d.id === row.id || d.code === row.code
        ? { ...d, blocksEnrollment: !d.blocksEnrollment }
        : d,
    );
  } else if (event.actionId === "delete") {
    removeDocument(row);
  }
}

// ── OrbisGrid Source & Columns for Form Fields Matrix ──
const fieldActions: ActionItem[] = [
  {
    id: "toggle-active",
    label: m.ui_copy_toggle_active_af75a006(),
    icon: "CheckCircle",
    secondary: true,
  },
  {
    id: "toggle-required",
    label: m.ui_copy_toggle_required_a6afbcac(),
    icon: "ShieldCheck",
    secondary: true,
  },
  {
    id: "toggle-duplicate",
    label: m.ui_copy_toggle_unique_aa5c4014(),
    icon: "LockClosed",
    secondary: true,
  },
];

const fieldGridSource = $derived(
  formFields.map((field, idx) => ({
    ...field,
    __idx: idx + 1,
    field_name: field.label?.() ?? l(field.nameAr ?? "", field.nameEn ?? ""),
    active_display: field.isActive
      ? m.ui_copy_active_60ced915()
      : m.academics_exams_center_disabled(),
    required_display: field.isActive
      ? field.isRequired
        ? m.ui_copy_required_1c464044()
        : m.ui_onboarding_progress_optional()
      : "—",
    duplicate_display: field.supportsDuplicate
      ? field.preventDuplicate
        ? m.ui_copy_strict_unique_be0bf346()
        : m.ui_copy_allow_duplicate_9bdc69d7()
      : "—",
  })),
);

const fieldGridColumns = $derived<OrbisColumnDef[]>([
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    minWidth: 48,
    flex: 0,
    pin: "left",
    readonly: true,
    align: "center",
  },
  {
    id: "field_name",
    prop: "field_name",
    header: m.ui_copy_field_name_b04bb75b(),
    name: m.ui_copy_field_name_b04bb75b(),
    width: 220,
    minWidth: 180,
    flex: 1,
    readonly: true,
    cellClass: "font-semibold",
  },
  {
    id: "key",
    prop: "key",
    header: m.ui_copy_key_813ba219(),
    name: m.ui_copy_key_813ba219(),
    width: 170,
    minWidth: 140,
    flex: 0,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "active_display",
    prop: "active_display",
    header: m.common_status(),
    name: m.common_status(),
    width: 130,
    minWidth: 110,
    flex: 0,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "required_display",
    prop: "required_display",
    header: m.ui_onboarding_progress_required_2(),
    name: m.ui_onboarding_progress_required_2(),
    width: 130,
    minWidth: 110,
    flex: 0,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "duplicate_display",
    prop: "duplicate_display",
    header: m.ui_copy_unique_c4f61bab(),
    name: m.ui_copy_unique_c4f61bab(),
    width: 140,
    minWidth: 120,
    flex: 0,
    type: "badge",
    align: "center",
    readonly: true,
  },
  {
    id: "actions",
    prop: "actions",
    header: m.ui_copy_settings_actions_fc61aaf9(),
    name: m.ui_copy_settings_actions_fc61aaf9(),
    width: 72,
    minWidth: 72,
    flex: 0,
    type: "action",
    align: "center",
    readonly: true,
    meta: { items: fieldActions },
  },
]);

function handleFieldGridAction(event: GridActionEvent) {
  const row = event.row as unknown as FieldConfig;
  if (!row) return;

  if (event.actionId === "toggle-active") {
    formFields = formFields.map((f) =>
      f.key === row.key ? { ...f, isActive: !f.isActive } : f,
    );
  } else if (event.actionId === "toggle-required") {
    formFields = formFields.map((f) =>
      f.key === row.key ? { ...f, isRequired: !f.isRequired } : f,
    );
  } else if (event.actionId === "toggle-duplicate") {
    if (row.supportsDuplicate) {
      formFields = formFields.map((f) =>
        f.key === row.key ? { ...f, preventDuplicate: !f.preventDuplicate } : f,
      );
    }
  }
}

// Save form
async function handleFormSave() {
  const payload = {
    admission: {
      institution_type: institutionType,
      numbering: {
        prefix: studentNumberPrefix,
        year_format:
          studentNumberYearFormat === "YEAR"
            ? "full"
            : studentNumberYearFormat === "YEAR2"
              ? "short"
              : "none",
        sequence_digits: studentNumberDigits,
        separator: "-",
      },
      policy: {
        requires_approval: requiresApproval,
        allow_no_guardian: allowNoGuardian,
        allow_duplicate_national_id: allowDuplicateNationalId,
        prevent_duplicate_full_name: preventDuplicateFullName,
        auto_assign_fees: autoAssignFees,
        max_class_capacity: maxClassCapacity,
        allow_late_enrollment: allowLateEnrollment,
        allow_waitlist: allowWaitlist,
        sibling_priority_enabled: siblingPriorityEnabled,
      },
      fields: formFields.map((f) => ({
        key: f.key,
        name_ar: f.nameAr,
        name_en: f.nameEn,
        is_active: f.isActive,
        is_required: f.isRequired,
        prevent_duplicate: f.preventDuplicate,
        supports_duplicate: f.supportsDuplicate,
      })),
    },
    enrollment: {
      is_configured: true,
      registration_enabled: registrationEnabled,
      require_admin_approval: requiresApproval,
      allow_waitlist: allowWaitlist,
      sibling_priority_enabled: siblingPriorityEnabled,
      max_class_size_default: maxClassCapacity,
      allow_late_enrollment: allowLateEnrollment,
    },
    student_sort: {
      field: studentSortField,
      direction: studentSortDirection,
      then_by: [
        {
          field: studentSortThenBy1Field,
          direction: studentSortThenBy1Direction,
        },
        {
          field: studentSortThenBy2Field,
          direction: studentSortThenBy2Direction,
        },
      ].filter((criterion) => criterion.field !== "none"),
    },
  };

  if (await onsave(payload)) {
    syncInitialState();
  }
}
</script>

<div class="flex flex-col gap-5 text-start pb-24">
  <!-- Tabs Navigation -->
  <Tabs value={activeTab} onValueChange={(v) => (activeTab = v as any)}>
    <div class="border-b border-border/60 overflow-x-auto scrollbar-hide">
      <TabsList variant="line" class="h-10 gap-2 p-0">
        <TabsTrigger value="policies" class="gap-2 px-3 text-xs font-medium">
          <UserBadgeCheck class="size-3.5" />
          <span>{m.ui_copy_admission_numbering_eca11847()}</span>
        </TabsTrigger>
        <TabsTrigger value="documents" class="gap-2 px-3 text-xs font-medium">
          <DocumentCheck class="size-3.5" />
          <span>{m.ui_copy_class_requirements_studio_f2d57d31()}</span>
          <Badge variant="secondary" class="ms-1 px-1.5 py-0 text-[10px] font-mono">
            {requiredDocuments.length}
          </Badge>
        </TabsTrigger>
        <TabsTrigger value="fields" class="gap-2 px-3 text-xs font-medium">
          <AdjustmentsHorizontal class="size-3.5" />
          <span>{m.ui_copy_form_fields_matrix_960721da()}</span>
        </TabsTrigger>
        <TabsTrigger value="sorting" class="gap-2 px-3 text-xs font-medium">
          <Funnel class="size-3.5" />
          <span>{m.settings_student_sort_tab()}</span>
        </TabsTrigger>
      </TabsList>
    </div>

    <!-- TAB 1: Policies & Student Numbering -->
    <TabsContent value="policies" class="space-y-5 pt-5">
      <!-- Student Numbering Card -->
      <Card class="overflow-hidden border-border/70 shadow-xs">
        <CardHeader class="border-b border-border/50 px-5 py-3.5">
          <CardTitle class="text-xs font-semibold">
            {m.ui_copy_student_id_numbering_format_347fd4b4()}
          </CardTitle>
          <CardAction>
            <div class="flex items-center gap-2">
              <span class="text-[10px] text-muted-foreground">{m.ui_copy_preview_e0036935()}</span>
              <Badge variant="lime" class="font-mono text-[10px] px-2 py-0.5 font-semibold">
                {studentNumberPreview}
              </Badge>
            </div>
          </CardAction>
        </CardHeader>

        <CardContent class="grid grid-cols-1 gap-4 p-6 text-start sm:grid-cols-3">
          <!-- Prefix -->
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-foreground">
              {m.ui_copy_prefix_9af3f0d2()}
            </Label>
            <Input
              bind:value={studentNumberPrefix}
              placeholder={m.settings_ui_student_number_prefix_example()}
              class="h-9 text-xs font-mono uppercase"
            />
          </div>

          <!-- Year Token Format -->
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-foreground">
              {m.ui_copy_include_year_fa9e283c()}
            </Label>
            <Select
              type="single"
              value={studentNumberYearFormat}
              onValueChange={(v) => (studentNumberYearFormat = v ?? "YEAR")}
            >
              <SelectTrigger class="h-9 text-xs">
                {studentNumberYearFormat === "YEAR"
                  ? m.ui_copy_full_4_digit_year_2026_3a1eaa6a()
                  : studentNumberYearFormat === "YEAR2"
                  ? m.ui_copy_short_2_digit_year_26_5f63ba6d()
                  : m.ui_copy_no_year_92c0ace0()}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="YEAR" class="text-xs">{m.ui_copy_full_4_digit_year_2026_3a1eaa6a()}</SelectItem>
                <SelectItem value="YEAR2" class="text-xs">{m.ui_copy_short_2_digit_year_26_5f63ba6d()}</SelectItem>
                <SelectItem value="NONE" class="text-xs">{m.ui_copy_no_year_92c0ace0()}</SelectItem>
              </SelectContent>
            </Select>
          </div>

          <!-- Digits Sequence -->
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-foreground">
              {m.ui_copy_sequence_digits_8d44beda()}
            </Label>
            <Select
              type="single"
              value={String(studentNumberDigits)}
              onValueChange={(v) => (studentNumberDigits = Number(v || 4))}
            >
              <SelectTrigger class="h-9 text-xs font-mono">
                {m.ui_copy_digits_2a437f20()} {m.settings_ui_student_number_digits_example({ count: studentNumberDigits, example: "1".padStart(studentNumberDigits, "0") })}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="3" class="text-xs font-mono">3 {m.ui_copy_digits_2a437f20()} (001)</SelectItem>
                <SelectItem value="4" class="text-xs font-mono">4 {m.ui_copy_digits_2a437f20()} (0001)</SelectItem>
                <SelectItem value="5" class="text-xs font-mono">5 {m.ui_copy_digits_2a437f20()} (00001)</SelectItem>
                <SelectItem value="6" class="text-xs font-mono">6 {m.ui_copy_digits_2a437f20()} (000001)</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </CardContent>
      </Card>

      <!-- Admission Policies Toggles Card -->
      <Card class="overflow-hidden border-border/70 shadow-xs">
        <CardHeader class="border-b border-border/50 px-5 py-3.5">
          <CardTitle class="text-xs font-semibold">
            {m.ui_copy_admission_enrollment_governance_rules_71d20dd7()}
          </CardTitle>
        </CardHeader>

        <CardContent class="flex flex-col divide-y divide-border/50 px-5 py-1">
          <!-- Enable Registration Portal -->
          <div class="py-2.5 flex items-center justify-between gap-4 first:pt-2">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_enable_registration_portal_dbaf8a8e()}
              </span>
            </div>
            <Switch bind:checked={registrationEnabled} />
          </div>

          <!-- Approval Workflow -->
          <div class="py-2.5 flex items-center justify-between gap-4">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_require_academic_registrar_admin_approval_b147c1b8()}
              </span>
            </div>
            <Switch bind:checked={requiresApproval} />
          </div>

          <!-- Allow Waitlist -->
          <div class="py-2.5 flex items-center justify-between gap-4">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_enable_waitlist_on_capacity_189ed812()}
              </span>
            </div>
            <Switch bind:checked={allowWaitlist} />
          </div>

          <!-- Sibling Priority -->
          <div class="py-2.5 flex items-center justify-between gap-4">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_sibling_priority_enrollment_b6d49ba5()}
              </span>
            </div>
            <Switch bind:checked={siblingPriorityEnabled} />
          </div>

          <!-- Allow Late Enrollment -->
          <div class="py-2.5 flex items-center justify-between gap-4">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_allow_late_enrollment_06114ddb()}
              </span>
            </div>
            <Switch bind:checked={allowLateEnrollment} />
          </div>

          <!-- Allow No Guardian -->
          <div class="py-2.5 flex items-center justify-between gap-4">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_allow_independent_enrollment_no_guardian_7ce5a41b()}
              </span>
            </div>
            <Switch bind:checked={allowNoGuardian} />
          </div>

          <!-- Prevent Duplicate National ID -->
          <div class="py-2.5 flex items-center justify-between gap-4">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_strict_unique_national_id_enforcement_7efa5e55()}
              </span>
            </div>
            <Switch
              checked={!allowDuplicateNationalId}
              onCheckedChange={(v) => (allowDuplicateNationalId = !v)}
            />
          </div>

          <!-- Prevent Duplicate Full Name -->
          <div class="py-2.5 flex items-center justify-between gap-4">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.settings_students_prevent_duplicate_full_name()}
              </span>
            </div>
            <Switch bind:checked={preventDuplicateFullName} />
          </div>

          <!-- Auto Assign Tuition Fees -->
          <div class="py-2.5 flex items-center justify-between gap-4">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_auto_assign_tuition_fee_template_on_enroll_5ed6c3b1()}
              </span>
            </div>
            <Switch bind:checked={autoAssignFees} />
          </div>

          <!-- Max Capacity -->
          <div class="py-2.5 flex items-center justify-between gap-4 last:pb-2">
            <div class="flex flex-col gap-0.5 text-start">
              <span class="text-xs font-bold text-foreground">
                {m.ui_copy_default_class_capacity_limit_700d9cac()}
              </span>
            </div>
            <Input
              type="number"
              bind:value={maxClassCapacity}
              min={5}
              max={200}
              class="h-9 w-24 text-xs font-mono text-center"
            />
          </div>
        </CardContent>
      </Card>
    </TabsContent>

    <!-- TAB 2: Class/Grade Requirements Studio with OrbisGrid -->
    <TabsContent value="documents" class="space-y-4 pt-4">
      <!-- Studio Header Actions Bar -->
      <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
        <div class="flex items-center gap-2">
          <Funnel class="w-4 h-4 text-muted-foreground" />
          <span class="text-xs font-semibold text-muted-foreground">{m.ui_copy_filter_class_grade_a161d4ac()}</span>
          <div class="w-56">
            <SectionSelect
              bind:value={selectedClassFilter}
              showAllOption={true}
              allOptionLabel={m.ui_copy_all_classes_grades_b92c9849()}
              placeholder={m.ui_copy_all_classes_grades_b92c9849()}
            />
          </div>
        </div>

        <Button
          variant="lime"
          size="sm"
          class="h-8 px-4 text-xs font-bold gap-1.5 cursor-pointer shrink-0"
          onclick={() => (isAddDocSheetOpen = true)}
        >
          <Plus class="w-3.5 h-3.5" />
          <span>{m.ui_copy_add_document_requirement_d6a40d4d()}</span>
        </Button>
      </div>

      <!-- Requirements OrbisGrid Container -->
      <div class="h-[calc(100dvh-16rem)] min-h-[28rem] w-full overflow-hidden">
        <OrbisGrid
          columns={docGridColumns}
          source={docGridSource}
          clientQuery readonly rtl={getLocale() === "ar"}
          onaction={handleDocGridAction}
          emptyTitle={m.ui_copy_no_document_requirements_configured_07292a9d()}
        />
      </div>
    </TabsContent>

    <!-- TAB 3: Form Fields Matrix with OrbisGrid -->
    <TabsContent value="fields" class="space-y-4 pt-4">
      <div class="h-[calc(100dvh-13rem)] min-h-[30rem] w-full overflow-hidden">
        <OrbisGrid
          columns={fieldGridColumns}
          source={fieldGridSource}
          clientQuery readonly rtl={getLocale() === "ar"}
          onaction={handleFieldGridAction}
          emptyTitle={m.ui_copy_no_form_fields_79d7bef7()}
        />
      </div>
    </TabsContent>

    <TabsContent value="sorting" class="space-y-5 pt-5">
      <Card class="overflow-hidden border-border/70 shadow-xs">
        <CardHeader class="border-b border-border/50 px-5 py-3.5">
          <CardTitle class="text-xs font-semibold">
            {m.settings_student_sort_title()}
          </CardTitle>
        </CardHeader>
        <CardContent class="grid grid-cols-1 gap-4 p-6 text-start sm:grid-cols-2">
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-foreground">
              {m.settings_student_sort_field()}
            </Label>
            <Select
              type="single"
              value={studentSortField}
              onValueChange={setPrimarySortField}
            >
              <SelectTrigger class="h-9 text-xs">
                {studentSortFieldLabel(studentSortField)}
              </SelectTrigger>
              <SelectContent>
                {#each studentSortFields as field (field)}
                  <SelectItem value={field} class="text-xs">
                    {studentSortFieldLabel(field)}
                  </SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </div>
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-foreground">
              {m.settings_student_sort_direction()}
            </Label>
            <Select
              type="single"
              value={studentSortDirection}
              onValueChange={(value) => (studentSortDirection = value ?? "asc")}
            >
              <SelectTrigger class="h-9 text-xs">
                {studentSortDirection === "desc"
                  ? m.settings_student_sort_descending()
                  : m.settings_student_sort_ascending()}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="asc" class="text-xs">
                  {m.settings_student_sort_ascending()}
                </SelectItem>
                <SelectItem value="desc" class="text-xs">
                  {m.settings_student_sort_descending()}
                </SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-foreground">
              {m.settings_student_sort_then_by()}
            </Label>
            <div class="flex gap-2">
              <Select
                type="single"
                value={studentSortThenBy1Field}
                onValueChange={setSecondarySortField}
              >
                <SelectTrigger class="h-9 min-w-0 flex-1 text-xs">
                  {studentSortThenBy1Field === "none"
                    ? m.settings_student_sort_none()
                    : studentSortFieldLabel(studentSortThenBy1Field)}
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="none" class="text-xs">
                    {m.settings_student_sort_none()}
                  </SelectItem>
                  {#each studentSortFields.filter((field) => field !== studentSortField && field !== studentSortThenBy2Field) as field (field)}
                    <SelectItem value={field} class="text-xs">
                      {studentSortFieldLabel(field)}
                    </SelectItem>
                  {/each}
                </SelectContent>
              </Select>
              {#if studentSortThenBy1Field !== "none"}
                <Select
                  type="single"
                  value={studentSortThenBy1Direction}
                  onValueChange={(value) =>
                    (studentSortThenBy1Direction = value ?? "asc")}
                >
                  <SelectTrigger class="h-9 w-32 text-xs">
                    {studentSortThenBy1Direction === "desc"
                      ? m.settings_student_sort_descending()
                      : m.settings_student_sort_ascending()}
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="asc" class="text-xs">
                      {m.settings_student_sort_ascending()}
                    </SelectItem>
                    <SelectItem value="desc" class="text-xs">
                      {m.settings_student_sort_descending()}
                    </SelectItem>
                  </SelectContent>
                </Select>
              {/if}
            </div>
          </div>
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-foreground">
              {m.settings_student_sort_then_by_second()}
            </Label>
            <div class="flex gap-2">
              <Select
                type="single"
                value={studentSortThenBy2Field}
                onValueChange={(value) =>
                  (studentSortThenBy2Field = value ?? "none")}
              >
                <SelectTrigger class="h-9 min-w-0 flex-1 text-xs">
                  {studentSortThenBy2Field === "none"
                    ? m.settings_student_sort_none()
                    : studentSortFieldLabel(studentSortThenBy2Field)}
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="none" class="text-xs">
                    {m.settings_student_sort_none()}
                  </SelectItem>
                  {#each studentSortFields.filter((field) => field !== studentSortField && field !== studentSortThenBy1Field) as field (field)}
                    <SelectItem value={field} class="text-xs">
                      {studentSortFieldLabel(field)}
                    </SelectItem>
                  {/each}
                </SelectContent>
              </Select>
              {#if studentSortThenBy2Field !== "none"}
                <Select
                  type="single"
                  value={studentSortThenBy2Direction}
                  onValueChange={(value) =>
                    (studentSortThenBy2Direction = value ?? "asc")}
                >
                  <SelectTrigger class="h-9 w-32 text-xs">
                    {studentSortThenBy2Direction === "desc"
                      ? m.settings_student_sort_descending()
                      : m.settings_student_sort_ascending()}
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="asc" class="text-xs">
                      {m.settings_student_sort_ascending()}
                    </SelectItem>
                    <SelectItem value="desc" class="text-xs">
                      {m.settings_student_sort_descending()}
                    </SelectItem>
                  </SelectContent>
                </Select>
              {/if}
            </div>
          </div>
        </CardContent>
      </Card>
    </TabsContent>
  </Tabs>

  <!-- Add Document Requirement Slide-over Sheet -->
  <AddDocumentRequirementSheet
    bind:open={isAddDocSheetOpen}
    oncreated={handleRequirementCreated}
  />

  <!-- Bottom Save Bar -->
  <SettingsBottomBar
    {isDirty}
    {isSaving}
    onsave={handleFormSave}
    onreset={resetToInitial}
  />
</div>
