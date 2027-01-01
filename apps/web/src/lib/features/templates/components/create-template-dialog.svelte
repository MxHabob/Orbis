<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { Button } from "@orbis/ui/button";
import { FormField } from "@orbis/ui";
import { api } from "#lib/api/client";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogFooter,
} from "@orbis/ui/dialog";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { templateInputSchema } from "@orbis/schemas";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";

interface Props {
  open: boolean;
  name: string;
  nameAr: string;
  docType: string;
  entityType: string;
  onsubmit: () => void;
}

let {
  open = $bindable(),
  name = $bindable(),
  nameAr = $bindable(),
  docType = $bindable(),
  entityType = $bindable(),
  onsubmit,
}: Props = $props();

import { getLocale } from "#lib/paraglide/runtime";

interface DataSourceOption {
  key: string;
  docType: string;
  label: string;
}

function defaultDataSources(): DataSourceOption[] {
  return [
    {
      key: "academic.monthly_kashf",
      docType: "MONTHLY_REPORT",
      label: m.template_ds_academic_monthly_kashf(),
    },
    {
      key: "academic.term_result",
      docType: "TERM_CERTIFICATE",
      label: m.template_ds_academic_term_result(),
    },
    {
      key: "academic.annual_result",
      docType: "ANNUAL_CERTIFICATE",
      label: m.template_ds_academic_annual_result(),
    },
    {
      key: "academic.class_results",
      docType: "REPORT",
      label: m.template_ds_academic_class_results(),
    },
    {
      key: "academic.transcript",
      docType: "TRANSCRIPT",
      label: m.template_ds_academic_transcript(),
    },
    {
      key: "exam.seating_plan",
      docType: "EXAM_REGISTER",
      label: m.template_ds_exam_seating_plan(),
    },
    {
      key: "exam.proctors",
      docType: "EXAM_CONTROL",
      label: m.template_ds_exam_proctors(),
    },
    {
      key: "exam.control_sheets",
      docType: "EXAM_CONTROL",
      label: m.template_ds_exam_control_sheets(),
    },
    {
      key: "org.door_and_seating_signs",
      docType: "ORGANIZATIONAL_SIGN",
      label: m.template_ds_org_door_signs(),
    },
    {
      key: "org.id_and_badges",
      docType: "ID_CARD",
      label: m.template_ds_org_id_badges(),
    },
    {
      key: "finance.fee_collection",
      docType: "FINANCE_REPORT",
      label: m.template_ds_finance_fee_collection(),
    },
    {
      key: "finance.account_statement",
      docType: "STATEMENT",
      label: m.template_ds_finance_account_statement(),
    },
    {
      key: "finance.payment_receipt",
      docType: "RECEIPT",
      label: m.template_ds_finance_payment_receipt(),
    },
    {
      key: "finance.accounting_report",
      docType: "ACCOUNTING_REPORT",
      label: m.template_ds_finance_accounting_report(),
    },
  ];
}

let dataSources = $state<DataSourceOption[]>(defaultDataSources());

$effect(() => {
  if (!open) return;
  const isArabic = getLocale() === "ar";
  api
    .listDocForgeSchemas()
    .then((schemas) => {
      if (Array.isArray(schemas) && schemas.length > 0) {
        dataSources = schemas.map((s) => ({
          key: s.provider_key,
          docType: s.document_type,
          label: isArabic ? s.name_ar : s.name,
        }));
      }
    })
    .catch(() => {
      dataSources = defaultDataSources();
    });
});

function dataSourceLabel(key: string): string {
  const match = dataSources.find((ds) => ds.key === key);
  return match ? match.label : key || m.template_ds_academic_term_result();
}

function handleDataSourceChange(key: string | undefined) {
  if (!key) return;
  entityType = key;
  const match = dataSources.find((ds) => ds.key === key);
  if (match) {
    docType = match.docType;
  }
}

function entityForDocument(type: string): string {
  const byDoc = dataSources.find((ds) => ds.docType === type);
  if (byDoc) return byDoc.key;
  if (type === "RECEIPT") return "finance.payment_receipt";
  if (type === "VOUCHER") return "finance.accounting_report";
  if (type === "EXAM_CARD") return "exam.seating_plan";
  if (type === "ID_CARD") return "org.id_and_badges";
  if (type === "REPORT") return "academic.class_results";
  if (type === "TRANSCRIPT") return "academic.transcript";
  return "academic.term_result";
}

function handleDocumentTypeChange(type: string | undefined) {
  if (!type) return;
  docType = type;
  entityType = entityForDocument(type);
}

function presetForDocument(type: string): string {
  if (type === "RECEIPT") return "receipt";
  if (type === "REPORT" || type === "TRANSCRIPT") return "transcript";
  if (
    type === "CERTIFICATE" ||
    type === "TERM_CERTIFICATE" ||
    type === "ANNUAL_CERTIFICATE"
  ) {
    return "certificate";
  }
  return "blank";
}

const form = new FormController({
  initialValues: {
    name: "",
    name_ar: "",
    description: "",
    entity_type: "",
    document_type: "",
    preset: "",
  },
  schema: templateInputSchema,
});

async function handleSubmit() {
  form.values = {
    name,
    name_ar: nameAr,
    description: "",
    entity_type: entityType,
    document_type: docType,
    preset: presetForDocument(docType),
  };
  if (await form.submit(async () => {})) onsubmit();
}

const documentTypes = [
  "MONTHLY_CERTIFICATE",
  "MIDTERM_CERTIFICATE",
  "TERM_CERTIFICATE",
  "ANNUAL_CERTIFICATE",
  "CERTIFICATE",
  "REPORT",
  "TRANSCRIPT",
  "ID_CARD",
  "EXAM_CARD",
  "RECEIPT",
  "VOUCHER",
];

function documentLabel(type: string) {
  const labels: Record<string, string> = {
    MONTHLY_CERTIFICATE: m.template_doc_monthly_certificate(),
    MIDTERM_CERTIFICATE: m.template_doc_midterm_certificate(),
    CERTIFICATE: m.template_doc_certificate(),
    ID_CARD: m.template_doc_id_card(),
    RECEIPT: m.template_doc_receipt(),
    EXAM_CARD: m.template_doc_seating(),
    REPORT: m.template_doc_report(),
    TRANSCRIPT: m.template_doc_transcript(),
    TERM_CERTIFICATE: m.template_doc_term_certificate(),
    ANNUAL_CERTIFICATE: m.template_doc_annual_certificate(),
    CUSTOM: m.template_doc_custom(),
  };
  return labels[type] ?? type;
}
</script>

<Dialog bind:open={open}>
  <DialogContent class="sm:max-w-120 text-start">
    <DialogHeader class="gap-0">
      <DialogTitle>{m.settings_templates_create_btn()}</DialogTitle>
    </DialogHeader>

    <div class="flex flex-col gap-5 py-2">
      <BilingualNameFields
        arId="name-ar"
        enId="name-en"
        arLabel={m.template_label_name_ar()}
        enLabel={m.template_label_name_en()}
        bind:arValue={nameAr}
        bind:enValue={name}
        arPlaceholder={m.template_placeholder_name_ar()}
        enPlaceholder={m.template_placeholder_name_en()}
        arError={form.errors.name_ar?.[0]}
        enError={form.errors.name?.[0]}
        kind="label"
        requestSuggestion={suggestLocalTranslation}
        enRequired
        disabled={form.isSubmitting}
        loadingMessage={m.bilingual_entry_loading()}
        failureMessage={m.bilingual_entry_failure()}
      />

      <FormField label={m.template_label_doc_type()} error={form.errors.document_type?.[0]} required>
        <Select type="single" value={docType} onValueChange={handleDocumentTypeChange}>
          <SelectTrigger>{documentLabel(docType)}</SelectTrigger>
          <SelectContent>
            {#each documentTypes as value (value)}
              <SelectItem value={value}>{documentLabel(value)}</SelectItem>
            {/each}
          </SelectContent>
        </Select>
      </FormField>

      <FormField label={m.template_label_entity()} error={form.errors.entity_type?.[0]} required>
        <Select type="single" value={entityType} onValueChange={handleDataSourceChange}>
          <SelectTrigger>{dataSourceLabel(entityType)}</SelectTrigger>
          <SelectContent>
            {#each dataSources as ds (ds.key)}
              <SelectItem value={ds.key}>{ds.label}</SelectItem>
            {/each}
          </SelectContent>
        </Select>
      </FormField>

      <p class="text-xs text-muted-foreground">
        {m.template_create_hint()}
      </p>
    </div>

    <DialogFooter class="gap-2">
      <Button variant="outline" size="sm" onclick={() => (open = false)}>{m.common_action_cancel()}</Button>
      <Button variant="default" size="sm" onclick={handleSubmit} disabled={form.isSubmitting}>{m.common_form_btn_create()}</Button>
    </DialogFooter>
  </DialogContent>
</Dialog>
