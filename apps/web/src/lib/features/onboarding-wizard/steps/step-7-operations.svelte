<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { api } from "$lib/api";
import type {
  OrganizationSettingsDto,
  DocumentRequirementDto,
} from "$lib/api/types";
import { toast } from "@orbis/ui";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Button } from "@orbis/ui/button";
import { Badge } from "@orbis/ui/badge";
import { Checkbox } from "@orbis/ui/checkbox";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { Check, Document, Plus, Trash } from "@orbis/icons";
import OnboardingSection from "../onboarding-section.svelte";
import OnboardingPresetBar from "../components/onboarding-preset-bar.svelte";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import { refreshOnboardingState } from "../refresh-onboarding-state";
import {
  createOnboardingOperationsQueries,
  useOnboardingQueryClient,
} from "../onboarding-queries";

let { orgId }: { orgId: string } = $props();

const queryClient = useOnboardingQueryClient();
const { settingsQuery, documentsQuery } = createOnboardingOperationsQueries(
  () => orgId,
);

const docRequirements = $derived<DocumentRequirementDto[]>(
  documentsQuery.data ?? [],
);
const isLoading = $derived(settingsQuery.isPending || documentsQuery.isPending);

let isSaving = $state(false);
let isSubmittingDoc = $state(false);
let settingsHydrated = $state(false);

// Registration Numbering Policy
let studentNumberPrefix = $state("STD");
let studentNumberYearFormat = $state("YYYY");
let studentNumberDigits = $state(4);
let studentNumberSeparator = $state("-");
let preventDuplicateNationalId = $state(true);

// Document Requirements Form
let docNameEn = $state("");
let docNameAr = $state("");
let docCode = $state("");
let docMandatory = $state(true);
let docBlocksEnrollment = $state(false);
let docCondition = $state("all_students");

$effect(() => {
  const settings = settingsQuery.data;
  if (!settingsHydrated && settings) {
    if (settings.admission?.numbering) {
      studentNumberPrefix = settings.admission.numbering.prefix || "STD";
      studentNumberYearFormat =
        settings.admission.numbering.year_format || "YYYY";
      studentNumberDigits = settings.admission.numbering.sequence_digits || 4;
      studentNumberSeparator = settings.admission.numbering.separator ?? "-";
    }
    if (settings.admission?.policy) {
      preventDuplicateNationalId =
        !settings.admission.policy.allow_duplicate_national_id;
    }
    settingsHydrated = true;
  }
});

const previewStudentId = $derived(() => {
  const year =
    studentNumberYearFormat === "YYYY"
      ? String(new Date().getFullYear())
      : studentNumberYearFormat === "YY"
        ? String(new Date().getFullYear()).slice(-2)
        : "";
  const seq = "1".padStart(Math.max(1, studentNumberDigits), "0");
  return [studentNumberPrefix || "STD", year, seq]
    .filter(Boolean)
    .join(studentNumberSeparator);
});

const PRESET_DOCUMENTS = [
  {
    nameEn: "Birth Certificate",
    nameAr: "شهادة الميلاد",
    code: "BIRTH_CERT",
    mandatory: true,
    blocks: false,
    condition: "all_students",
  },
  {
    nameEn: "National ID / Passport",
    nameAr: "الهوية الوطنية / الجواز",
    code: "NATIONAL_ID",
    mandatory: true,
    blocks: true,
    condition: "all_students",
  },
  {
    nameEn: "Previous School Transcript",
    nameAr: "الشهادة المدرسية السابقة",
    code: "PREV_TRANSCRIPT",
    mandatory: true,
    blocks: false,
    condition: "transfer_students_only",
  },
  {
    nameEn: "Guardian Authorization",
    nameAr: "تفويض ولي الأمر",
    code: "GUARDIAN_AUTH",
    mandatory: true,
    blocks: false,
    condition: "all_students",
  },
];

async function invalidateOperationsQueries() {
  await Promise.all([
    queryClient.invalidateQueries({
      queryKey: ["onboarding", "settings", orgId],
    }),
    queryClient.invalidateQueries({
      queryKey: ["onboarding", "document-requirements", orgId],
    }),
  ]);
}

async function handleSaveRegistrationPolicy() {
  isSaving = true;
  try {
    const currentSettings: OrganizationSettingsDto =
      settingsQuery.data ?? (await api.getSettings());
    await api.updateSettings({
      ...currentSettings,
      admission: {
        ...currentSettings.admission,
        numbering: {
          prefix: studentNumberPrefix.trim().toUpperCase(),
          year_format: studentNumberYearFormat,
          sequence_digits: studentNumberDigits,
          separator: studentNumberSeparator,
        },
        policy: {
          requires_approval:
            currentSettings.admission?.policy?.requires_approval ?? false,
          allow_no_guardian:
            currentSettings.admission?.policy?.allow_no_guardian ?? false,
          allow_duplicate_national_id: !preventDuplicateNationalId,
          auto_assign_fees:
            currentSettings.admission?.policy?.auto_assign_fees ?? true,
          max_class_capacity:
            currentSettings.admission?.policy?.max_class_capacity ?? 30,
          allow_late_enrollment:
            currentSettings.admission?.policy?.allow_late_enrollment ?? false,
          allow_waitlist:
            currentSettings.admission?.policy?.allow_waitlist ?? true,
          sibling_priority_enabled:
            currentSettings.admission?.policy?.sibling_priority_enabled ?? true,
        },
      },
      enrollment: {
        is_configured: true,
        registration_enabled:
          currentSettings.enrollment?.registration_enabled ?? true,
        require_admin_approval:
          currentSettings.enrollment?.require_admin_approval ?? true,
        allow_waitlist: currentSettings.enrollment?.allow_waitlist ?? true,
        sibling_priority_enabled:
          currentSettings.enrollment?.sibling_priority_enabled ?? true,
        max_class_size_default:
          currentSettings.enrollment?.max_class_size_default ?? 25,
        allow_late_enrollment:
          currentSettings.enrollment?.allow_late_enrollment ?? false,
      },
    });

    await invalidateOperationsQueries();
    await refreshOnboardingState(orgId, m.common_action_failed());
    toast.success(m.onboarding_step7_policy_saved_success());
  } catch (err: any) {
    toast.error(err?.message || m.onboarding_step7_policy_err());
  } finally {
    isSaving = false;
  }
}

async function handleCreateDocRequirement() {
  if (!docNameEn.trim() && !docNameAr.trim()) {
    toast.error(m.onboarding_step7_doc_err_name());
    return;
  }

  isSubmittingDoc = true;
  try {
    await api.createDocumentRequirement({
      code:
        docCode.trim() ||
        (docNameEn.trim() || docNameAr.trim())
          .toUpperCase()
          .replace(/[^A-Z0-9]+/g, "_")
          .replace(/^_+|_+$/g, "") ||
        `DOC_${docRequirements.length + 1}`,
      name_en: docNameEn.trim() || docNameAr.trim(),
      name_ar: docNameAr.trim() || docNameEn.trim(),
      is_mandatory: docMandatory,
      blocks_enrollment: docBlocksEnrollment,
      target_type: "global",
      condition: docCondition,
    });

    docNameEn = "";
    docNameAr = "";
    docCode = "";
    docMandatory = false;
    docBlocksEnrollment = false;
    docCondition = "all_students";
    await invalidateOperationsQueries();
    await refreshOnboardingState(orgId, m.common_action_failed());
    toast.success(m.onboarding_step7_doc_created_success());
  } catch (err: any) {
    toast.error(err?.message || m.onboarding_step7_err_create_doc());
  } finally {
    isSubmittingDoc = false;
  }
}

function applyDocumentPreset(preset: (typeof PRESET_DOCUMENTS)[number]) {
  docNameEn = preset.nameEn;
  docNameAr = preset.nameAr;
  docCode = preset.code;
  docMandatory = preset.mandatory;
  docBlocksEnrollment = preset.blocks;
  docCondition = preset.condition;
}

async function handleDeleteDocRequirement(id: string) {
  try {
    await api.deleteDocumentRequirement(id);
    await invalidateOperationsQueries();
    await refreshOnboardingState(orgId, m.common_action_failed());
    toast.success(m.common_docs_delete_success());
  } catch (err: any) {
    toast.error(err?.message || m.common_action_failed());
  }
}
</script>

{#if isLoading}
  <div class="flex flex-col items-center justify-center py-12 text-muted-foreground">
    <div class="h-7 w-7 animate-spin rounded-full border-2 border-primary border-t-transparent mb-3"></div>
    <p class="text-sm">{m.onboarding_step7_loading()}</p>
  </div>
{:else}
  <div class="flex flex-col gap-5">
    <!-- Registration Numbering & Policy -->
    <OnboardingSection
      title={m.onboarding_step7_numbering_title()}
      description={m.onboarding_step7_auto_gen()}
    >
      <div class="flex flex-col gap-4">
        <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          <div class="space-y-1.5">
            <Label class="text-xs">Prefix</Label>
            <Input
              bind:value={studentNumberPrefix}
              placeholder="STD"
              class="h-9 text-sm font-mono uppercase"
            />
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">YYYY / YY</Label>
            <Select type="single" bind:value={studentNumberYearFormat}>
              <SelectTrigger class="h-9 w-full text-sm">
                <span>
                  {studentNumberYearFormat === "YYYY"
                    ? "YYYY (2026)"
                    : studentNumberYearFormat === "YY"
                      ? "YY (26)"
                      : "—"}
                </span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="YYYY">YYYY (2026)</SelectItem>
                <SelectItem value="YY">YY (26)</SelectItem>
                <SelectItem value="none">—</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">{m.onboarding_step7_pattern_label()}</Label>
            <Input
              type="number"
              bind:value={studentNumberDigits}
              min={2}
              max={8}
              class="h-9 text-sm font-mono"
            />
          </div>
          <div class="space-y-1.5">
            <Label class="text-xs">- /</Label>
            <Select type="single" bind:value={studentNumberSeparator}>
              <SelectTrigger class="h-9 w-full text-sm">
                <span>{studentNumberSeparator || "—"}</span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="-">-</SelectItem>
                <SelectItem value="/">/</SelectItem>
                <SelectItem value="">—</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-3 border-t border-border/50 pt-3">
          <Badge variant="outline" class="font-mono text-xs">
            {previewStudentId()}
          </Badge>

          <Label
            for="prevent-dup-national-id"
            class="flex items-center gap-2 text-xs text-foreground cursor-pointer font-normal"
          >
            <Checkbox
              id="prevent-dup-national-id"
              bind:checked={preventDuplicateNationalId}
            />
            <span>{m.onboarding_step7_prevent_dup()}</span>
          </Label>
        </div>

        <div class="flex justify-end">
          <Button
            type="button"
            size="sm"
            disabled={isSaving}
            onclick={handleSaveRegistrationPolicy}
            class="gap-1.5"
          >
            <Check class="h-3.5 w-3.5" />
            {isSaving
              ? m.onboarding_step7_saving_btn()
              : m.onboarding_step7_save_policy_btn()}
          </Button>
        </div>
      </div>
    </OnboardingSection>

    <!-- Document Requirements -->
    <OnboardingSection
      title={m.onboarding_step7_docs_title()}
      description={m.onboarding_step7_docs_desc()}
    >
      <div class="flex flex-col gap-4">
        <OnboardingPresetBar title={m.onboarding_step7_quick_docs()}>
          {#each PRESET_DOCUMENTS as preset}
            <Button
              type="button"
              variant="outline"
              size="sm"
              class="h-7 text-xs"
              onclick={() => applyDocumentPreset(preset)}
            >
              {preset.nameAr}
            </Button>
          {/each}
        </OnboardingPresetBar>

        <div class="grid gap-3 md:grid-cols-3">
          <div class="md:col-span-2">
            <BilingualNameFields
              arId="step7-doc-name-ar"
              enId="step7-doc-name-en"
              arLabel={m.onboarding_step7_doc_name_ar()}
              enLabel={m.onboarding_step7_doc_name_en()}
              bind:arValue={docNameAr}
              bind:enValue={docNameEn}
              arPlaceholder={m.onboarding_step7_doc_name_ar_placeholder()}
              enPlaceholder={m.onboarding_step7_doc_name_en_placeholder()}
              kind="label"
              requestSuggestion={suggestLocalTranslation}
              loadingMessage={m.bilingual_entry_loading()}
              failureMessage={m.bilingual_entry_failure()}
            />
          </div>
          <div class="flex flex-col gap-1.5">
            <Label class="text-xs font-semibold text-muted-foreground">{m.onboarding_step7_doc_code()}</Label>
            <Input
              bind:value={docCode}
              placeholder="BIRTH_CERT"
              class="h-8 text-sm font-mono uppercase"
            />
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="flex flex-wrap items-center gap-4">
            <Label
              for="doc-mandatory-checkbox"
              class="flex items-center gap-2 text-xs text-foreground cursor-pointer font-normal"
            >
              <Checkbox id="doc-mandatory-checkbox" bind:checked={docMandatory} />
              <span>{m.onboarding_step7_doc_mandatory()}</span>
            </Label>
            <Label
              for="doc-blocks-checkbox"
              class="flex items-center gap-2 text-xs text-foreground cursor-pointer font-normal"
            >
              <Checkbox
                id="doc-blocks-checkbox"
                bind:checked={docBlocksEnrollment}
              />
              <span>{m.onboarding_step7_doc_blocking()}</span>
            </Label>
          </div>

          <Button
            type="button"
            size="sm"
            disabled={isSubmittingDoc}
            onclick={handleCreateDocRequirement}
            class="gap-1.5"
          >
            <Plus class="h-3.5 w-3.5" />
            {isSubmittingDoc
              ? m.onboarding_step7_adding_btn()
              : m.onboarding_step7_add_doc_btn()}
          </Button>
        </div>

        {#if docRequirements.length > 0}
          <div class="divide-y divide-border/50 border-t border-border/50 pt-2">
            {#each docRequirements as doc (doc.id)}
              <div class="flex items-center justify-between gap-3 py-2.5">
                <div class="flex items-center gap-2.5 min-w-0">
                  <Document class="h-4 w-4 shrink-0 text-primary/70" />
                  <div class="min-w-0">
                    <div class="text-sm font-medium truncate">
                      {doc.name_ar || doc.name_en}
                    </div>
                    <div class="text-[11px] text-muted-foreground font-mono">
                      {doc.code}
                    </div>
                  </div>
                </div>
                <div class="flex items-center gap-2 shrink-0">
                  {#if doc.is_mandatory}
                    <Badge variant="outline" class="text-[10px]">
                      {m.onboarding_step7_required_badge()}
                    </Badge>
                  {/if}
                  {#if doc.blocks_enrollment}
                    <Badge variant="outline" class="text-[10px]">
                      {m.onboarding_step7_blocking_badge()}
                    </Badge>
                  {/if}
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon"
                    class="h-7 w-7 text-muted-foreground hover:text-destructive"
                    onclick={() => handleDeleteDocRequirement(doc.id)}
                  >
                    <Trash class="h-3.5 w-3.5" />
                  </Button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </OnboardingSection>
  </div>
{/if}
