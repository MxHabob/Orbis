<script lang="ts">
import { LoadingIndicator, toast } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type DefaultSubjectDto,
  type SectionDto,
} from "$lib/api";
import {
  createClassesQuery,
  createSubjectsQuery,
} from "$lib/features/academics/queries";
import { createOrgUnitsQuery } from "$lib/features/settings/queries";
import {
  createOnboardingDefaultsQuery,
  useOnboardingQueryClient,
} from "../onboarding-queries";
import { l } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Checkbox } from "@orbis/ui/checkbox";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Badge } from "@orbis/ui/badge";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import OnboardingSection from "../onboarding-section.svelte";
import OnboardingPresetBar from "../components/onboarding-preset-bar.svelte";
import DeleteRecordButton from "../components/delete-record-button.svelte";
import { refreshOnboardingState } from "../refresh-onboarding-state";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import ClassCreateSheet from "$lib/features/academics/components/class-create-sheet.svelte";
import { Pencil } from "@orbis/icons";

let { orgId }: { orgId: string } = $props();

const queryClient = useOnboardingQueryClient();
const subjectsQuery = createSubjectsQuery(() => orgId);
const classesQuery = createClassesQuery(() => orgId);
const unitsQuery = createOrgUnitsQuery(() => orgId);
const defaultsQuery = createOnboardingDefaultsQuery(() => orgId);

const subjects = $derived(subjectsQuery.data ?? []);
const classes = $derived(classesQuery.data ?? []);
const orgUnits = $derived(unitsQuery.data ?? []);
const educationStages = $derived(defaultsQuery.data?.education_stages ?? []);
const defaultSubjects = $derived(defaultsQuery.data?.default_subjects ?? []);
const isLoading = $derived(
  subjectsQuery.isLoading ||
    classesQuery.isLoading ||
    unitsQuery.isLoading ||
    defaultsQuery.isLoading,
);

let isSubmittingSubject = $state(false);
let isSubmittingClass = $state(false);
let isProvisioningStages = $state(false);
let isProvisioningSubjects = $state(false);
let selectedStageCodes = $state<string[]>([]);
let hasInitializedStages = $state(false);

// Subject Creation Form
let subjectName = $state("");
let subjectNameAr = $state("");
let subjectCode = $state("");
let subjectCreditHours = $state("3");

// Class Creation Form
let className = $state("");
let classNameAr = $state("");
let classGrade = $state("");
let classTrack = $state("");
let classCapacity = $state<number>(30);
let selectedUnitId = $state("");

// Class Edit Sheet
let isEditClassOpen = $state(false);
let editingClass = $state<SectionDto | null>(null);

$effect(() => {
  if (educationStages.length > 0 && !hasInitializedStages) {
    selectedStageCodes = educationStages.map((s) => s.code);
    hasInitializedStages = true;
  }
});

$effect(() => {
  if (orgUnits.length > 0 && !selectedUnitId) {
    selectedUnitId = String(orgUnits[0].id);
  }
});

const remainingDefaultSubjects = $derived(
  defaultSubjects.filter(
    (preset) =>
      !subjects.some(
        (subject) => subject.code.toLowerCase() === preset.code.toLowerCase(),
      ),
  ),
);

function applyDefaultSubject(subject: DefaultSubjectDto) {
  subjectName = subject.name;
  subjectNameAr = subject.name_ar;
  subjectCode = subject.code;
  subjectCreditHours = String(subject.credit_hours);
}

function toggleStageSelection(code: string) {
  selectedStageCodes = selectedStageCodes.includes(code)
    ? selectedStageCodes.filter((c) => c !== code)
    : [...selectedStageCodes, code];
}

async function invalidateAcademics() {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: queryKeys.academic.all }),
  ]);
  await refreshOnboardingState(orgId, m.common_action_failed());
}

async function handleProvisionDefaultSubjects() {
  if (isProvisioningSubjects) return;
  isProvisioningSubjects = true;
  try {
    await api.onboardingProvisionDefaults({ provision_subjects: true } as any);
    await invalidateAcademics();
    toast.success(m.onboarding_step4_subjects_imported_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isProvisioningSubjects = false;
  }
}

async function handleProvisionSelectedStages() {
  if (selectedStageCodes.length === 0 || isProvisioningStages) return;
  isProvisioningStages = true;
  try {
    await api.onboardingProvisionDefaults({
      provision_stages_and_grades: true,
      stage_codes: selectedStageCodes,
    } as any);
    await invalidateAcademics();
    toast.success(m.onboarding_step4_classes_imported_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isProvisioningStages = false;
  }
}

async function handleCreateSubject() {
  if (!subjectName.trim() && !subjectNameAr.trim()) {
    toast.error(m.onboarding_step4_subject_err_name());
    return;
  }
  const resolvedCode =
    subjectCode.trim() || `SUB-${String(subjects.length + 1).padStart(2, "0")}`;
  if (
    subjects.some(
      (subject) => subject.code.toLowerCase() === resolvedCode.toLowerCase(),
    )
  ) {
    toast.error(m.onboarding_step4_subject_duplicate_code());
    return;
  }

  isSubmittingSubject = true;
  try {
    await api.createSubject({
      code: resolvedCode,
      name: subjectName.trim() || subjectNameAr.trim(),
      name_ar: subjectNameAr.trim() || undefined,
      credit_hours: String(Math.max(1, Number(subjectCreditHours) || 3)),
    });
    subjectName = "";
    subjectNameAr = "";
    subjectCode = "";
    subjectCreditHours = "3";
    await invalidateAcademics();
    toast.success(m.onboarding_step4_subject_created_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmittingSubject = false;
  }
}

async function handleCreateClass() {
  if (!selectedUnitId) {
    toast.error(m.shared_ui_organizational_unit_required());
    return;
  }
  if (!className.trim() && !classNameAr.trim()) {
    toast.error(m.onboarding_step4_class_err_name());
    return;
  }

  isSubmittingClass = true;
  try {
    await api.createSection({
      unit_id: selectedUnitId,
      name: className.trim() || classNameAr.trim(),
      name_ar: classNameAr.trim() || undefined,
      level: classGrade.trim() || undefined,
      track: classTrack.trim() || undefined,
      capacity: Math.max(1, Number(classCapacity) || 30),
    });
    className = "";
    classNameAr = "";
    classGrade = "";
    classTrack = "";
    classCapacity = 30;
    await invalidateAcademics();
    toast.success(m.onboarding_step4_class_created_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmittingClass = false;
  }
}

function openEditClass(cls: SectionDto) {
  editingClass = cls;
  isEditClassOpen = true;
}

async function deleteClass(cls: SectionDto) {
  await api.deleteSection(String(cls.id));
  await invalidateAcademics();
  toast.success(m.academics_class_delete_success());
}
</script>

<div class="space-y-5">
  {#if isLoading}
    <div class="flex items-center justify-center gap-2 p-12 text-sm text-muted-foreground">
      <LoadingIndicator size={16} class="size-4 text-primary" />
      <span>{m.common_control_loading()}</span>
    </div>
  {:else}
    <!-- Section 1: Subjects & Courses -->
    <OnboardingSection
      title={m.onboarding_step4_subjects_title()}
      description={m.onboarding_step4_subjects_desc()}
      badge={subjects.length > 0 ? `${subjects.length}` : undefined}
      isComplete={subjects.length > 0}
    >
      <div class="space-y-4">
        {#if defaultSubjects.length > 0}
          <OnboardingPresetBar
            title={m.onboarding_step4_quick_subjects()}
            description={m.onboarding_step4_quick_subjects_desc()}
          >
            {#each defaultSubjects as subject (subject.code)}
              <Button
                variant="outline"
                size="sm"
                disabled={isSubmittingSubject || isProvisioningSubjects}
                onclick={() => applyDefaultSubject(subject)}
                class="text-xs"
              >
                {l(subject.name_ar, subject.name)}
              </Button>
            {/each}
            {#if remainingDefaultSubjects.length > 0}
              <Button
                variant="lime"
                size="sm"
                disabled={isSubmittingSubject || isProvisioningSubjects}
                onclick={handleProvisionDefaultSubjects}
                class="text-xs font-semibold"
              >
                {m.onboarding_step4_import_subjects_btn()}
              </Button>
            {/if}
          </OnboardingPresetBar>
        {/if}

        <div class="space-y-4">
          <BilingualNameFields
            arId="onboarding-subject-name-ar"
            enId="onboarding-subject-name-en"
            arLabel={m.onboarding_step4_subject_name_ar()}
            enLabel={m.onboarding_step4_subject_name_en()}
            bind:arValue={subjectNameAr}
            bind:enValue={subjectName}
            arPlaceholder={m.onboarding_step4_subject_name_ar_placeholder()}
            enPlaceholder={m.onboarding_step4_subject_name_en_placeholder()}
            kind="label"
            requestSuggestion={suggestLocalTranslation}
            replaceUneditedInitialValues
            disabled={isSubmittingSubject}
            loadingMessage={m.bilingual_entry_loading()}
            failureMessage={m.bilingual_entry_failure()}
          />

          <div class="grid gap-3 sm:grid-cols-2">
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.onboarding_step4_subject_code()}
              </Label>
              <Input
                bind:value={subjectCode}
                placeholder="MATH-01"
                class="font-mono text-xs"
              />
            </div>
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.onboarding_step4_subject_credits()}
              </Label>
              <Input
                type="number"
                bind:value={subjectCreditHours}
                placeholder="3"
              />
            </div>
          </div>

          <div class="flex justify-end">
            <Button
              variant="default"
              size="sm"
              disabled={isSubmittingSubject || (!subjectName.trim() && !subjectNameAr.trim())}
              onclick={handleCreateSubject}
              class="text-xs font-semibold"
            >
              {isSubmittingSubject ? m.common_control_loading() : m.onboarding_step4_add_subject_btn()}
            </Button>
          </div>
        </div>

        {#if subjects.length > 0}
          <div class="space-y-2 border-t border-border/50 pt-4">
            <span class="text-xs font-semibold text-muted-foreground">
              {m.onboarding_step4_configured_subjects()}
            </span>
            <div class="grid gap-2 sm:grid-cols-3">
              {#each subjects as sub (sub.id)}
                <div class="flex items-center justify-between rounded-md border border-border/60 bg-background p-2.5 text-xs">
                  <div class="min-w-0 flex-1">
                    <div class="truncate font-medium text-foreground">
                      {l(sub.name_ar, sub.name)}
                    </div>
                    <div class="font-mono text-[10px] text-muted-foreground">
                      {sub.code} · {sub.credit_hours || 3}h
                    </div>
                  </div>
                  <Badge variant="secondary" class="text-[10px]">
                    {m.onboarding_step4_subject_core_badge()}
                  </Badge>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </OnboardingSection>

    <!-- Section 2: Classes & Sections -->
    <OnboardingSection
      title={m.onboarding_step4_classes_title()}
      description={m.onboarding_step4_classes_desc()}
      badge={classes.length > 0 ? `${classes.length}` : undefined}
      isComplete={classes.length > 0}
    >
      <div class="space-y-4">
        {#if educationStages.length > 0}
          <div class="space-y-3 border-b border-border/40 pb-4">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="space-y-0.5">
                <p class="text-xs font-semibold text-foreground">
                  {m.onboarding_step4_quick_classes()}
                </p>
                <p class="text-[11px] text-muted-foreground">
                  {m.onboarding_step4_quick_classes_desc()}
                </p>
              </div>
              <Button
                type="button"
                variant="lime"
                size="sm"
                disabled={isProvisioningStages || selectedStageCodes.length === 0}
                onclick={handleProvisionSelectedStages}
                class="text-xs font-semibold cursor-pointer"
              >
                {isProvisioningStages ? m.common_saving() : m.onboarding_step4_import_classes_btn()}
              </Button>
            </div>
            <div class="flex flex-wrap gap-2">
              {#each educationStages as stage (stage.code)}
                {@const isSelected = selectedStageCodes.includes(stage.code)}
                <label
                  class="flex cursor-pointer items-center gap-2 rounded-md border px-3 py-1.5 text-xs transition-colors {isSelected
                    ? 'border-primary/50 bg-primary/5 text-foreground'
                    : 'border-border/60 bg-background text-muted-foreground hover:border-border'}"
                >
                  <Checkbox
                    checked={isSelected}
                    disabled={isProvisioningStages}
                    onCheckedChange={() => toggleStageSelection(stage.code)}
                  />
                  <span class="font-medium">{l(stage.name_ar, stage.name)}</span>
                  <Badge variant="outline" class="px-1 py-0 text-[10px]">
                    {stage.levels.length}
                  </Badge>
                </label>
              {/each}
            </div>
          </div>
        {/if}

        <div class="space-y-4">
          {#if orgUnits.length > 1}
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">{m.common_word_unit()}</Label>
              <Select
                type="single"
                bind:value={selectedUnitId}
                disabled={isSubmittingClass}
              >
                <SelectTrigger class="w-full sm:max-w-xs">
                  {orgUnits.find((unit) => String(unit.id) === selectedUnitId)?.name_ar ||
                    orgUnits.find((unit) => String(unit.id) === selectedUnitId)?.name ||
                    m.common_word_unit()}
                </SelectTrigger>
                <SelectContent>
                  {#each orgUnits as unit (unit.id)}
                    <SelectItem value={String(unit.id)}>
                      {l(unit.name_ar, unit.name)}
                    </SelectItem>
                  {/each}
                </SelectContent>
              </Select>
            </div>
          {/if}

          <BilingualNameFields
            arId="onboarding-class-name-ar"
            enId="onboarding-class-name-en"
            arLabel={m.onboarding_step4_class_name_ar()}
            enLabel={m.onboarding_step4_class_name_en()}
            bind:arValue={classNameAr}
            bind:enValue={className}
            arPlaceholder={m.onboarding_step4_class_name_ar_placeholder()}
            enPlaceholder={m.onboarding_step4_class_name_en_placeholder()}
            kind="label"
            requestSuggestion={suggestLocalTranslation}
            replaceUneditedInitialValues
            disabled={isSubmittingClass}
            loadingMessage={m.bilingual_entry_loading()}
            failureMessage={m.bilingual_entry_failure()}
          />

          <div class="grid gap-3 sm:grid-cols-3">
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.onboarding_step4_class_grade()}
              </Label>
              <Input bind:value={classGrade} placeholder="Grade 1" />
            </div>
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.onboarding_step4_class_capacity()}
              </Label>
              <Input type="number" bind:value={classCapacity} placeholder="30" />
            </div>
            <div class="space-y-1.5">
              <Label class="text-xs font-medium">
                {m.settings_general_educational_track()}
              </Label>
              <Input bind:value={classTrack} disabled={isSubmittingClass} />
            </div>
          </div>

          <div class="flex justify-end">
            <Button
              variant="default"
              size="sm"
              disabled={isSubmittingClass || (!className.trim() && !classNameAr.trim())}
              onclick={handleCreateClass}
              class="text-xs font-semibold"
            >
              {isSubmittingClass ? m.common_control_loading() : m.onboarding_step4_add_class_btn()}
            </Button>
          </div>
        </div>

        {#if classes.length > 0}
          <div class="space-y-2 border-t border-border/50 pt-4">
            <span class="text-xs font-semibold text-muted-foreground">
              {m.onboarding_step4_configured_classes()}
            </span>
            <div class="grid gap-2 sm:grid-cols-3">
              {#each classes as cls (cls.id)}
                <div class="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-background p-2.5 text-xs">
                  <div class="min-w-0 flex-1">
                    <div class="truncate font-medium text-foreground">
                      {l(cls.name_ar, cls.name)}
                    </div>
                    <div class="text-[10px] text-muted-foreground">
                      {cls.level || "—"} · {cls.capacity || 30}
                    </div>
                  </div>
                  <div class="flex shrink-0 items-center gap-1">
                    <Badge variant="outline" class="border-emerald-500/30 text-[10px] text-emerald-600 dark:text-emerald-400">
                      {m.onboarding_active_badge()}
                    </Badge>
                    <Button
                      variant="ghost"
                      size="icon-xs"
                      aria-label={m.common_action_edit()}
                      title={m.common_action_edit()}
                      onclick={() => openEditClass(cls)}
                    >
                      <Pencil class="size-3.5 text-muted-foreground" />
                    </Button>
                    <DeleteRecordButton
                      label={l(cls.name_ar, cls.name) || cls.code || ""}
                      onDelete={() => deleteClass(cls)}
                    />
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </OnboardingSection>
  {/if}
</div>

<ClassCreateSheet
  bind:open={isEditClassOpen}
  {orgId}
  section={editingClass}
  onSuccess={invalidateAcademics}
/>
