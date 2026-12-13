import type { VariableType } from "@docforge/core";
import type {
  DocForgeDataSourceSchema,
  DocForgeFieldDef,
} from "$lib/api/entity-profile.types";
import type { TemplateDto } from "$lib/api/types";
import * as m from "$lib/paraglide/messages";

export function templateBindingSchemas() {
  const organization = {
    type: "object",
    label: m.template_schema_organization_group(),
    properties: {
      country_name: {
        type: "string",
        label: m.template_schema_country_name(),
      },
      ministry_name: {
        type: "string",
        label: m.template_schema_ministry_name(),
      },
      region_name: {
        type: "string",
        label: m.template_schema_region_name(),
      },
      phone: {
        type: "string",
        label: m.settings_general_phone(),
      },
      email: {
        type: "string",
        label: m.template_schema_org_email(),
      },
      address: {
        type: "string",
        label: m.template_schema_org_address(),
      },
      tax_id: {
        type: "string",
        label: m.template_schema_org_tax_id(),
      },
      currency: {
        type: "string",
        label: m.template_schema_currency(),
      },
      website: {
        type: "string",
        label: m.settings_general_website(),
      },
      name_ar: {
        type: "string",
        label: m.template_schema_organization_name_ar(),
      },
      name: {
        type: "string",
        label: m.template_schema_organization_name_en(),
      },
      logo_url: {
        type: "string",
        label: m.template_schema_organization_logo(),
      },
      primary_color: {
        type: "string",
        label: m.template_schema_org_primary_color(),
      },
      emblem_url: {
        type: "string",
        label: m.template_schema_ministry_emblem(),
      },
    },
  };
  return {
    student: {
      type: "object",
      label: m.template_schema_student_group(),
      properties: {
        name: {
          type: "string",
          label: m.template_schema_student_full_name(),
        },
        student_number: {
          type: "string",
          label: m.template_schema_student_number(),
        },
        studentNumber: {
          type: "string",
          label: m.template_schema_student_number(),
        },
        national_id: {
          type: "string",
          label: m.template_schema_student_national_id(),
        },
        nationalId: {
          type: "string",
          label: m.template_schema_student_national_id(),
        },
        seat_number: {
          type: "string",
          label: m.template_schema_student_seat_number(),
        },
        section_name: {
          type: "string",
          label: m.template_schema_student_class_section(),
        },
        sectionName: {
          type: "string",
          label: m.template_schema_student_class_section(),
        },
        sectionNameAr: {
          type: "string",
          label: m.template_schema_student_class_section(),
        },
        section_name_ar: {
          type: "string",
          label: m.template_schema_student_class_section(),
        },
        grade_level: {
          type: "string",
          label: m.template_schema_student_grade_level(),
        },
        academic_calendar: {
          type: "string",
          label: m.template_schema_academic_year(),
        },
        birth_date: { type: "string", label: m.template_schema_birth_date() },
        birth_place: {
          type: "string",
          label: m.template_schema_birth_place(),
        },
        nationality: {
          type: "string",
          label: m.template_schema_nationality(),
        },
        guardian_name: {
          type: "string",
          label: m.template_schema_guardian_name(),
        },
        avatar_url: {
          type: "image",
          label: m.ui_copy_student_profile_photo_de522661(),
        },
        avatarUrl: {
          type: "image",
          label: m.ui_copy_student_profile_photo_de522661(),
        },
      },
    },
    academic: {
      type: "object",
      label: m.template_schema_academic_group(),
      properties: {
        subjects: {
          type: "array",
          label: m.template_schema_subjects_grades_table(),
          items: { type: "object" },
        },
        annual_total: {
          type: "number",
          label: m.template_schema_annual_total(),
        },
        max_score: {
          type: "number",
          label: m.template_schema_maximum_score(),
        },
        min_score: {
          type: "number",
          label: m.template_schema_minimum_score(),
        },
        percentage: {
          type: "string",
          label: m.template_schema_cumulative_percentage(),
        },
        appreciation: {
          type: "string",
          label: m.template_schema_overall_grade(),
        },
        status: { type: "string", label: m.template_schema_final_result() },
        rank_in_class: {
          type: "string",
          label: m.template_schema_class_rank(),
        },
        originalScore: {
          type: "number",
          label: m.template_schema_original_score(),
        },
        graceMarks: {
          type: "number",
          label: m.template_schema_grace_marks(),
        },
        isResit: {
          type: "string",
          label: m.template_schema_resit_round(),
        },
      },
    },
    summary: {
      type: "object",
      label: m.template_schema_summary_group(),
      properties: {
        total_score: {
          type: "number",
          label: m.template_schema_total_score(),
        },
        percentage: {
          type: "string",
          label: m.template_schema_overall_percentage(),
        },
        status: {
          type: "string",
          label: m.template_schema_academic_status_decision(),
        },
        appreciation: {
          type: "string",
          label: m.template_schema_cumulative_grade(),
        },
        rank_in_class: {
          type: "string",
          label: m.template_schema_academic_rank(),
        },
      },
    },
    report: {
      type: "object",
      label: m.template_schema_report_group(),
      properties: {
        period_name: {
          type: "string",
          label: m.template_schema_report_period(),
        },
        academic_calendar: {
          type: "string",
          label: m.template_schema_academic_year(),
        },
        issued_date: {
          type: "string",
          label: m.template_schema_issued_date(),
        },
        principal_name: {
          type: "string",
          label: m.template_schema_principal_name(),
        },
        class_teacher: {
          type: "string",
          label: m.template_schema_class_teacher(),
        },
        verification_url: {
          type: "string",
          label: m.template_schema_verification_qr(),
        },
      },
    },
    exam: {
      type: "object",
      label: m.template_schema_exam_group(),
      properties: {
        session_name: {
          type: "string",
          label: m.template_schema_exam_session_name(),
        },
        hall_name: { type: "string", label: m.template_schema_exam_hall() },
        seating_number: {
          type: "string",
          label: m.template_schema_official_seat_number(),
        },
        desk_number: {
          type: "string",
          label: m.template_schema_desk_number(),
        },
        subject_name: {
          type: "string",
          label: m.template_schema_subject_name(),
        },
        exam_date: {
          type: "string",
          label: m.template_schema_exam_date_time(),
        },
        total_count: {
          type: "string",
          label: m.template_schema_committee_student_count(),
        },
      },
    },
    employee: {
      type: "object",
      label: m.template_schema_employee_group(),
      properties: {
        name: { type: "string", label: m.template_schema_employee_name() },
        job_title: { type: "string", label: m.template_schema_job_title() },
        employee_number: {
          type: "string",
          label: m.template_schema_employee_number(),
        },
        department: { type: "string", label: m.template_schema_department() },
      },
    },
    receipt: {
      type: "object",
      label: m.template_schema_receipt_group(),
      properties: {
        number: { type: "string", label: m.template_schema_receipt_number() },
        date: { type: "string", label: m.template_schema_receipt_date() },
        payerName: {
          type: "string",
          label: m.template_schema_payer_recipient(),
        },
        payerPhone: {
          type: "string",
          label: m.template_schema_payer_phone(),
        },
        studentName: {
          type: "string",
          label: m.template_schema_student_name(),
        },
        amount: { type: "number", label: m.template_schema_amount_numeric() },
        currency: {
          type: "string",
          label: m.template_schema_currency(),
        },
        amountWords: {
          type: "string",
          label: m.template_schema_amount_words(),
        },
        description: {
          type: "string",
          label: m.template_schema_description(),
        },
        paymentMethod: {
          type: "string",
          label: m.template_schema_payment_method(),
        },
        accountName: {
          type: "string",
          label: m.template_schema_treasury_account(),
        },
        referenceNumber: {
          type: "string",
          label: m.template_schema_reference_number(),
        },
        checkoutUrl: {
          type: "string",
          label: m.template_schema_checkout_url(),
        },
        cashierName: {
          type: "string",
          label: m.template_schema_cashier_name(),
        },
        zatca_qr: {
          type: "string",
          label: m.template_schema_zatca_qr(),
        },
      },
    },
    voucher: {
      type: "object",
      label: m.template_schema_voucher_group(),
      properties: {
        number: { type: "string", label: m.template_schema_receipt_number() },
        date: { type: "string", label: m.template_schema_receipt_date() },
        primaryName: {
          type: "string",
          label: m.template_schema_voucher_beneficiary(),
        },
        secondaryName: {
          type: "string",
          label: m.template_schema_voucher_source(),
        },
        amount: { type: "number", label: m.template_schema_amount_numeric() },
        currency: {
          type: "string",
          label: m.template_schema_currency(),
        },
        description: {
          type: "string",
          label: m.template_schema_description(),
        },
        cashierName: {
          type: "string",
          label: m.template_schema_cashier_name(),
        },
        status: {
          type: "string",
          label: m.template_schema_voucher_status(),
        },
      },
    },
    org: organization,
    $org: organization,
    $system: {
      type: "object",
      label: m.template_schema_system_group(),
      properties: {
        date: { type: "date", label: m.template_schema_issued_date() },
        time: { type: "string", label: m.template_schema_current_time() },
        year: { type: "string", label: m.template_schema_current_year() },
      },
    },
  };
}

type SchemaNode = {
  type: VariableType | "object";
  label?: string;
  labelAr?: string;
  properties?: Record<string, SchemaNode>;
  items?: SchemaNode;
};

function variableType(dataType: string): VariableType {
  switch (dataType) {
    case "number":
    case "decimal":
    case "percentage":
    case "currency":
      return "number";
    case "date":
    case "datetime":
    case "hijri_date":
      return "date";
    case "boolean":
    case "image":
    case "array":
      return dataType;
    default:
      return "string";
  }
}

function setSchemaPath(
  schema: Record<string, SchemaNode>,
  path: string,
  node: SchemaNode,
) {
  const segments = path.split(".");
  const key = segments.pop();
  if (!key) return;
  let properties = schema;
  for (const segment of segments) {
    const parent = (properties[segment] ??= { type: "object", properties: {} });
    properties = parent.properties ??= {};
  }
  properties[key] = node;
}

export function resolveTemplateBindingSchemas(
  sources: DocForgeDataSourceSchema[],
  template: Pick<TemplateDto, "code" | "entity_type" | "document_type">,
) {
  const candidates = sources.filter(
    (source) => source.document_type === template.document_type,
  );
  const provider =
    sources.find((source) => source.provider_key === template.entity_type) ??
    candidates.find(
      (source) => source.provider_key.replaceAll("_", "-") === template.code,
    ) ??
    (candidates.length === 1 ? candidates[0] : undefined);
  const base = templateBindingSchemas() as Record<string, SchemaNode>;
  if (!provider) return base;

  const schema: Record<string, SchemaNode> = { ...base };
  const fieldNode = (field: DocForgeFieldDef): SchemaNode => ({
    type: variableType(field.data_type),
    label: field.label,
    labelAr: field.label_ar,
  });
  for (const field of provider.fields) {
    setSchemaPath(schema, field.key, fieldNode(field));
  }
  for (const table of provider.tables) {
    const columns: Record<string, SchemaNode> = {};
    for (const column of table.columns) {
      setSchemaPath(columns, column.key, fieldNode(column));
    }
    setSchemaPath(schema, table.key, {
      type: "array",
      label: table.label,
      labelAr: table.label_ar,
      items: { type: "object", properties: columns },
    });
  }
  return schema;
}
