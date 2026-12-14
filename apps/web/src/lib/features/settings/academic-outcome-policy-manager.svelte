<script lang="ts">
import { onMount } from "svelte";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { toast } from "@orbis/ui";

const isArabic = $derived(getLocale() === "ar");
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Switch } from "@orbis/ui/switch";
import { Card, CardContent } from "@orbis/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  api,
  extractErrorMessage,
  type OrganizationSettingsDto,
} from "$lib/api";
import type {
  EntityProfile,
  TermAggregationStrategy,
} from "$lib/api/entity-profile.types";
import { academicContext } from "$lib/stores/academic-context.svelte";
import SettingsFormSkeleton from "$lib/shared/skeletons/settings-form-skeleton.svelte";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";

type RoundingMode = "round_half_up" | "round_up" | "round_down" | "truncate";
type RankingScope = "class" | "grade_level" | "org_unit" | "cohort";
type TiePolicy = "standard_competition" | "dense" | "fractional";
type FinancialClearanceMode = "ignore" | "warn" | "block";

interface PolicyForm {
  passingThreshold: string;
  honorsThreshold: string;
  minimumFinalExamScore: string;
  maxFailedSubjects: string;
  minimumAttendance: string;
  rankingEnabled: boolean;
  showTiedRankLabel: boolean;
  rankingScope: RankingScope;
  tiePolicy: TiePolicy;
  roundingMode: RoundingMode;
  decimalPlaces: string;
  maxDisplayedRank: string;
  gpaHonorsThreshold: string;
  gpaGoodStandingThreshold: string;
  gpaWarningThreshold: string;
  excludeWithdrawn: boolean;
  enrollmentAutoClose: boolean;
  gradeEntryAutoClose: boolean;
  allowGradeEditAfterClose: boolean;
  gradeEditApproval: boolean;
  autoGraduateFinalLevel: boolean;
  checkAttendanceInPromotion: boolean;
  autoAssessTargetFees: boolean;
  financialClearanceMode: FinancialClearanceMode;
  levelProgressionOrder: string;
  termAggregationStrategy: TermAggregationStrategy;
  graceEnabled: boolean;
  graceMinEligiblePct: string;
  graceMaxPerSubject: string;
  graceMaxPerStudent: string;
  graceMaxSubjects: string;
  resitEnabled: boolean;
  maxFailedSubjectsForResit: string;
  maxFailedSubjectsForConditionalPass: string;
  resitScoreCapPct: string;
  allowCarryover: boolean;
  maxCarryoverSubjects: string;
  weekStartsOn: number;
  workingDays: number[];
}

const aggregationStrategyOptions: Array<{
  value: TermAggregationStrategy;
  label: () => string;
}> = [
  { value: "hybrid", label: m.settings_policy_agg_hybrid },
  { value: "sub_periods_average", label: m.settings_policy_agg_sub_periods },
  { value: "direct_components", label: m.settings_policy_agg_direct },
];

const financialClearanceOptions: Array<{
  value: FinancialClearanceMode;
  label: () => string;
}> = [
  { value: "warn", label: m.settings_promo_clearance_warn },
  { value: "block", label: m.settings_promo_clearance_block },
  { value: "ignore", label: m.settings_promo_clearance_ignore },
];

let isLoading = $state(true);
let isSaving = $state(false);
let settings = $state<OrganizationSettingsDto | null>(null);
let entityProfile = $state<EntityProfile | null>(null);
let form = $state<PolicyForm | null>(null);
let initialSnapshot = $state("");

function enumValue<T extends string>(
  value: string | undefined,
  choices: readonly T[],
  label: string,
  fallback: T,
): T {
  if (value === undefined) return fallback;
  const choice = choices.find((item) => item === value);
  if (choice !== undefined) return choice;
  throw new Error(`The saved ${label} value is unsupported: ${value}`);
}

function hydrate(
  value: OrganizationSettingsDto,
  profile?: EntityProfile | null,
) {
  const academic = value.academic;
  if (!academic)
    throw new Error("Academic settings were not returned by the API.");
  settings = value;
  if (profile !== undefined) {
    entityProfile = profile;
  }
  const activeProfile = profile ?? entityProfile;
  const gp = activeProfile?.policy?.grace_marks_policy;
  const rp = activeProfile?.policy?.resit_policy;
  const nextForm: PolicyForm = {
    passingThreshold: String(academic.passing_threshold_percentage ?? 50),
    honorsThreshold: String(academic.honors_threshold_percentage ?? 85),
    minimumFinalExamScore:
      academic.minimum_final_exam_score == null
        ? ""
        : String(academic.minimum_final_exam_score),
    maxFailedSubjects: String(
      academic.max_failed_subjects_for_conditional_pass ?? 2,
    ),
    minimumAttendance: String(academic.min_attendance_rate ?? 75),
    rankingEnabled: academic.ranking_enabled ?? true,
    showTiedRankLabel:
      (academic as typeof academic & { show_tied_rank_label?: boolean })
        .show_tied_rank_label ?? true,
    rankingScope: enumValue(
      typeof academic.ranking_scope === "string"
        ? academic.ranking_scope
        : undefined,
      ["class", "grade_level", "org_unit", "cohort"],
      "ranking scope",
      "class",
    ),
    tiePolicy: enumValue(
      typeof academic.tie_policy === "string" ? academic.tie_policy : undefined,
      ["standard_competition", "dense", "fractional"],
      "tie policy",
      "standard_competition",
    ),
    roundingMode: enumValue(
      typeof academic.rounding_mode === "string"
        ? academic.rounding_mode
        : undefined,
      ["round_half_up", "round_up", "round_down", "truncate"],
      "rounding mode",
      "round_half_up",
    ),
    decimalPlaces: String(academic.decimal_places ?? 2),
    maxDisplayedRank:
      academic.max_displayed_rank == null
        ? ""
        : String(academic.max_displayed_rank),
    gpaHonorsThreshold: String(academic.gpa_honors_threshold ?? "3.5"),
    gpaGoodStandingThreshold: String(
      academic.gpa_good_standing_threshold ?? "2.0",
    ),
    gpaWarningThreshold: String(academic.gpa_warning_threshold ?? "1.75"),
    excludeWithdrawn: academic.exclude_withdrawn ?? true,
    enrollmentAutoClose: academic.enrollment_auto_close ?? true,
    gradeEntryAutoClose: academic.grade_entry_auto_close ?? true,
    allowGradeEditAfterClose: academic.allow_grade_edit_after_close ?? false,
    gradeEditApproval: academic.grade_edit_approval ?? true,
    autoGraduateFinalLevel: academic.auto_graduate_final_level ?? false,
    checkAttendanceInPromotion: value.promotion?.check_attendance ?? true,
    autoAssessTargetFees: value.promotion?.auto_assess_target_fees ?? false,
    financialClearanceMode: enumValue(
      value.promotion?.financial_clearance_mode,
      ["ignore", "warn", "block"],
      "financial clearance mode",
      "warn",
    ),
    levelProgressionOrder: (
      value.promotion?.level_progression_order ?? []
    ).join(", "),
    termAggregationStrategy:
      activeProfile?.policy?.term_aggregation_strategy ?? "hybrid",
    graceEnabled: gp?.enabled ?? false,
    graceMinEligiblePct: String(gp?.min_eligible_percentage ?? 40),
    graceMaxPerSubject: String(gp?.max_grace_per_subject ?? 10),
    graceMaxPerStudent: String(gp?.max_total_grace_per_student ?? 10),
    graceMaxSubjects: String(gp?.max_subjects_eligible ?? 2),
    resitEnabled: activeProfile?.policy?.resit_enabled ?? true,
    maxFailedSubjectsForResit: String(
      activeProfile?.policy?.max_failed_subjects_for_resit ?? 3,
    ),
    maxFailedSubjectsForConditionalPass: String(
      activeProfile?.policy?.max_failed_subjects_for_conditional_pass ?? 0,
    ),
    resitScoreCapPct:
      rp?.score_cap_percentage == null ? "" : String(rp.score_cap_percentage),
    allowCarryover: rp?.allow_carryover ?? false,
    maxCarryoverSubjects: String(rp?.max_carryover_subjects ?? 0),
    weekStartsOn: activeProfile?.calendar?.week_starts_on ?? 7,
    workingDays: [
      ...(activeProfile?.calendar?.working_days ?? [7, 1, 2, 3, 4, 5]),
    ],
  };
  form = nextForm;
  initialSnapshot = JSON.stringify(nextForm);
}

const isDirty = $derived(
  initialSnapshot !== "" &&
    form !== null &&
    JSON.stringify(form) !== initialSnapshot,
);

function resetPolicy() {
  if (initialSnapshot) {
    form = JSON.parse(initialSnapshot);
  }
}

function scopeLabel(value: RankingScope): string {
  switch (value) {
    case "class":
      return m.settings_academic_policy_scope_class();
    case "grade_level":
      return m.settings_academic_policy_scope_grade();
    case "org_unit":
      return m.settings_academic_policy_scope_org();
    case "cohort":
      return m.settings_academic_policy_scope_cohort();
  }
}

function tieLabel(value: TiePolicy): string {
  switch (value) {
    case "standard_competition":
      return m.settings_academic_policy_tie_standard();
    case "dense":
      return m.settings_academic_policy_tie_dense();
    case "fractional":
      return m.settings_academic_policy_tie_fractional();
  }
}

async function loadSettings() {
  isLoading = true;
  try {
    const loadedSettings = await api.getSettings();
    const loadedProfile =
      (loadedSettings as { entity_profile?: EntityProfile | null })
        .entity_profile ?? null;
    hydrate(loadedSettings, loadedProfile);
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    isLoading = false;
  }
}

onMount(loadSettings);

function numericValue(
  value: string | number | null | undefined,
  label: string,
  options?: {
    integer?: boolean;
    minimum?: number;
    maximum?: number;
  },
): number {
  const raw = String(value ?? "").trim();
  const number = Number(raw);
  if (
    raw === "" ||
    !Number.isFinite(number) ||
    (options?.integer && !Number.isInteger(number)) ||
    (options?.minimum !== undefined && number < options.minimum) ||
    (options?.maximum !== undefined && number > options.maximum)
  ) {
    throw new Error(`${label} has an invalid value.`);
  }
  return number;
}

function optionalNumericValue(
  value: string | number | null | undefined,
  label: string,
  options?: { integer?: boolean; minimum?: number; maximum?: number },
): number | null {
  return String(value ?? "").trim() === ""
    ? null
    : numericValue(value, label, options);
}

async function savePolicy() {
  if (!settings?.academic || !form) return;
  isSaving = true;
  try {
    const latestSettings = await api.getSettings();
    if (!latestSettings.academic) {
      throw new Error("Academic settings were not returned by the API.");
    }
    const nextEntityProfile = entityProfile
      ? {
          ...entityProfile,
          version: (entityProfile.version ?? 0) + 1,
          calendar: {
            ...entityProfile.calendar,
            week_starts_on: form.weekStartsOn,
            working_days: [...form.workingDays],
          },
          policy: {
            ...entityProfile.policy,
            term_aggregation_strategy: form.termAggregationStrategy,
            resit_enabled: form.resitEnabled,
            max_failed_subjects_for_resit: numericValue(
              form.maxFailedSubjectsForResit,
              "Max failed subjects for resit",
              { integer: true, minimum: 0 },
            ),
            max_failed_subjects_for_conditional_pass: numericValue(
              form.maxFailedSubjectsForConditionalPass,
              "Max failed subjects for conditional pass",
              { integer: true, minimum: 0 },
            ),
            grace_marks_policy: {
              enabled: form.graceEnabled,
              min_eligible_percentage: numericValue(
                form.graceMinEligiblePct,
                "Grace min eligible %",
                { minimum: 0, maximum: 100 },
              ),
              max_grace_per_subject: numericValue(
                form.graceMaxPerSubject,
                "Grace max per subject",
                { minimum: 0 },
              ),
              max_total_grace_per_student: numericValue(
                form.graceMaxPerStudent,
                "Grace max per student",
                { minimum: 0 },
              ),
              max_subjects_eligible: numericValue(
                form.graceMaxSubjects,
                "Grace max eligible subjects",
                { integer: true, minimum: 0 },
              ),
            },
            resit_policy: {
              score_cap_percentage: optionalNumericValue(
                form.resitScoreCapPct,
                "Resit score cap %",
                { minimum: 0, maximum: 100 },
              ),
              allow_carryover: form.allowCarryover,
              max_carryover_subjects: numericValue(
                form.maxCarryoverSubjects,
                "Max carryover subjects",
                { integer: true, minimum: 0 },
              ),
            },
          },
        }
      : undefined;

    const updatedSettings = await api.updateSettings({
      ...latestSettings,
      ...(nextEntityProfile
        ? {
            entity_profile: nextEntityProfile as unknown as NonNullable<
              import("$lib/api").OrganizationSettingsDto["entity_profile"]
            >,
          }
        : {}),
      academic: {
        ...latestSettings.academic,
        passing_threshold_percentage: String(
          numericValue(form.passingThreshold, "Passing threshold", {
            minimum: 0,
            maximum: 100,
          }),
        ),
        honors_threshold_percentage: String(
          numericValue(form.honorsThreshold, "Honors threshold", {
            minimum: 0,
            maximum: 100,
          }),
        ),
        minimum_final_exam_score:
          optionalNumericValue(
            form.minimumFinalExamScore,
            "Minimum final exam score",
            {
              minimum: 0,
            },
          )?.toString() ?? null,
        max_failed_subjects_for_conditional_pass: numericValue(
          form.maxFailedSubjects,
          "Maximum failed subjects",
          { integer: true, minimum: 0 },
        ),
        min_attendance_rate: String(
          numericValue(form.minimumAttendance, "Minimum attendance rate", {
            minimum: 0,
            maximum: 100,
          }),
        ),
        ranking_enabled: form.rankingEnabled,
        show_tied_rank_label: form.showTiedRankLabel,
        ranking_scope: form.rankingScope,
        tie_policy: form.tiePolicy,
        max_displayed_rank: optionalNumericValue(
          form.maxDisplayedRank,
          "Maximum displayed rank",
          { integer: true, minimum: 1 },
        ),
        gpa_honors_threshold: String(
          numericValue(form.gpaHonorsThreshold, "GPA honors threshold", {
            minimum: 0,
            maximum: 5,
          }),
        ),
        gpa_good_standing_threshold: String(
          numericValue(
            form.gpaGoodStandingThreshold,
            "GPA good standing threshold",
            { minimum: 0, maximum: 5 },
          ),
        ),
        gpa_warning_threshold: String(
          numericValue(form.gpaWarningThreshold, "GPA warning threshold", {
            minimum: 0,
            maximum: 5,
          }),
        ),
        exclude_withdrawn: form.excludeWithdrawn,
        enrollment_auto_close: form.enrollmentAutoClose,
        grade_entry_auto_close: form.gradeEntryAutoClose,
        allow_grade_edit_after_close: form.allowGradeEditAfterClose,
        grade_edit_approval: form.gradeEditApproval,
        auto_graduate_final_level: form.autoGraduateFinalLevel,
      } as import("$lib/api").AcademicSettingsDto,
      promotion: {
        financial_clearance_mode: form.financialClearanceMode,
        check_attendance: form.checkAttendanceInPromotion,
        auto_assess_target_fees: form.autoAssessTargetFees,
        level_progression_order: form.levelProgressionOrder
          .split(",")
          .map((item) => item.trim())
          .filter(Boolean),
      },
    });
    const savedProfile = ((
      updatedSettings as { entity_profile?: typeof entityProfile }
    ).entity_profile ??
      nextEntityProfile ??
      entityProfile) as typeof entityProfile;
    hydrate(updatedSettings, savedProfile);
    if (savedProfile) {
      academicContext.entityProfile = savedProfile;
    }
    toast.success(m.settings_academic_policy_saved());
  } catch (error: unknown) {
    toast.error(extractErrorMessage(error));
  } finally {
    isSaving = false;
  }
}
</script>

<div class="h-full w-full flex flex-col overflow-hidden bg-background">
  <main class="min-h-0 flex-1 overflow-y-auto p-6 scrollbar-hide pb-28">
    <div class="w-full max-w-7xl mx-auto flex flex-col gap-6">
      {#if isLoading}
        <SettingsFormSkeleton />
      {:else if form}
        <div class="grid grid-cols-1 xl:grid-cols-2 gap-6 w-full items-stretch">
          <!-- Outcomes & Thresholds -->
          <Card class="overflow-hidden border-border/70 shadow-xs">
            <CardContent class="grid grid-cols-1 gap-5 p-6 sm:grid-cols-2">
              <div class="flex flex-col gap-1.5">
                <Label for="policy-passing" class="text-xs font-medium text-foreground">
                  {m.settings_academic_policy_passing_threshold()}
                </Label>
                <Input
                  id="policy-passing"
                  type="number"
                  min="0"
                  max="100"
                  class="h-9 text-xs"
                  bind:value={form.passingThreshold}
                  disabled={isSaving}
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <Label for="policy-honors" class="text-xs font-medium text-foreground">
                  {m.settings_academic_policy_honors_threshold()}
                </Label>
                <Input
                  id="policy-honors"
                  type="number"
                  min="0"
                  max="100"
                  class="h-9 text-xs"
                  bind:value={form.honorsThreshold}
                  disabled={isSaving}
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <Label for="policy-final-exam" class="text-xs font-medium text-foreground">
                  {m.settings_academic_policy_minimum_exam()}
                </Label>
                <Input
                  id="policy-final-exam"
                  type="number"
                  min="0"
                  class="h-9 text-xs"
                  bind:value={form.minimumFinalExamScore}
                  disabled={isSaving}
                />
              </div>

              <div class="flex flex-col gap-1.5">
                <Label for="policy-failed-subjects" class="text-xs font-medium text-foreground">
                  {m.settings_academic_policy_max_failed()}
                </Label>
                <Input
                  id="policy-failed-subjects"
                  type="number"
                  min="0"
                  step="1"
                  class="h-9 text-xs"
                  bind:value={form.maxFailedSubjects}
                  disabled={isSaving}
                />
              </div>

              <div class="flex flex-col gap-1.5 sm:col-span-2">
                <Label for="policy-attendance" class="text-xs font-medium text-foreground">
                  {m.settings_academic_policy_min_attendance()}
                </Label>
                <Input
                  id="policy-attendance"
                  type="number"
                  min="0"
                  max="100"
                  class="h-9 text-xs"
                  bind:value={form.minimumAttendance}
                  disabled={isSaving}
                />
              </div>
            </CardContent>
          </Card>

          <!-- Ranking & Precision -->
          <Card class="overflow-hidden border-border/70 shadow-xs">
            <CardContent class="flex flex-col gap-5 p-6">
              <div class="flex items-center justify-between {form.rankingEnabled ? 'border-b border-border/40 pb-4' : ''}">
                <span class="text-xs font-semibold text-foreground">
                  {m.settings_academic_policy_ranking_enabled()}
                </span>
                <Switch
                  id="policy-ranking"
                  checked={form.rankingEnabled}
                  onCheckedChange={(checked) => {
                    if (form) form.rankingEnabled = checked;
                  }}
                  disabled={isSaving}
                />
              </div>

              {#if form.rankingEnabled}
                <div class="grid grid-cols-1 gap-5 sm:grid-cols-2">
                  <div class="flex flex-col gap-1.5">
                    <Label class="text-xs font-medium text-foreground">
                      {m.settings_academic_policy_ranking_scope()}
                    </Label>
                    <Select
                      type="single"
                      value={form.rankingScope}
                      onValueChange={(val) => {
                        if (form && val) form.rankingScope = val as RankingScope;
                      }}
                      disabled={isSaving}
                    >
                      <SelectTrigger class="h-9 w-full text-xs">
                        {scopeLabel(form.rankingScope)}
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="class">{m.settings_academic_policy_scope_class()}</SelectItem>
                        <SelectItem value="grade_level">{m.settings_academic_policy_scope_grade()}</SelectItem>
                        <SelectItem value="org_unit">{m.settings_academic_policy_scope_org()}</SelectItem>
                        <SelectItem value="cohort">{m.settings_academic_policy_scope_cohort()}</SelectItem>
                      </SelectContent>
                    </Select>
                  </div>

                  <div class="flex flex-col gap-1.5">
                    <Label class="text-xs font-medium text-foreground">
                      {m.settings_academic_policy_tie_policy()}
                    </Label>
                    <Select
                      type="single"
                      value={form.tiePolicy}
                      onValueChange={(val) => {
                        if (form && val) form.tiePolicy = val as TiePolicy;
                      }}
                      disabled={isSaving}
                    >
                      <SelectTrigger class="h-9 w-full text-xs">
                        {tieLabel(form.tiePolicy)}
                      </SelectTrigger>
                      <SelectContent>
                        <SelectItem value="standard_competition">{m.settings_academic_policy_tie_standard()}</SelectItem>
                        <SelectItem value="dense">{m.settings_academic_policy_tie_dense()}</SelectItem>
                        <SelectItem value="fractional">{m.settings_academic_policy_tie_fractional()}</SelectItem>
                      </SelectContent>
                    </Select>
                  </div>

                  <div class="flex items-center justify-between gap-3 sm:col-span-2 rounded-md border border-border/50 bg-muted/20 px-3 py-2.5">
                    <div class="space-y-0.5 text-start">
                      <Label for="policy-show-tied-rank" class="text-xs font-medium text-foreground">
                        {m.settings_academic_policy_show_tied_rank()}
                      </Label>
                      <p class="text-[11px] text-muted-foreground">
                        {m.settings_academic_policy_show_tied_rank_desc()}
                      </p>
                    </div>
                    <Switch
                      id="policy-show-tied-rank"
                      checked={form.showTiedRankLabel}
                      onCheckedChange={(checked) => {
                        if (form) form.showTiedRankLabel = checked;
                      }}
                      disabled={isSaving}
                    />
                  </div>
                  <div class="flex flex-col gap-1.5 sm:col-span-2">
                    <Label for="policy-max-rank" class="text-xs font-medium text-foreground">
                      {m.settings_academic_policy_max_rank()}
                    </Label>
                    <Input
                      id="policy-max-rank"
                      type="number"
                      min="1"
                      step="1"
                      class="h-9 text-xs"
                      bind:value={form.maxDisplayedRank}
                      disabled={isSaving}
                    />
                  </div>
                </div>
              {/if}
            </CardContent>
          </Card>

          <!-- GPA Thresholds & Governance -->
          <Card class="overflow-hidden border-border/70 shadow-xs">
            <CardContent class="flex flex-col gap-5 p-6">
              <h2 class="text-sm font-semibold text-foreground text-start">
                {m.settings_academic_gpa_governance_title()}
              </h2>

              <div class="grid grid-cols-1 gap-4 sm:grid-cols-3">
                <div class="flex flex-col gap-1.5 text-start">
                  <Label for="policy-gpa-honors" class="text-xs font-medium text-foreground">
                    {m.settings_academic_gpa_honors()}
                  </Label>
                  <Input
                    id="policy-gpa-honors"
                    type="number"
                    min="0"
                    max="5"
                    step="0.01"
                    class="h-9 text-xs"
                    bind:value={form.gpaHonorsThreshold}
                    disabled={isSaving}
                  />
                </div>

                <div class="flex flex-col gap-1.5 text-start">
                  <Label for="policy-gpa-standing" class="text-xs font-medium text-foreground">
                    {m.settings_academic_gpa_good_standing()}
                  </Label>
                  <Input
                    id="policy-gpa-standing"
                    type="number"
                    min="0"
                    max="5"
                    step="0.01"
                    class="h-9 text-xs"
                    bind:value={form.gpaGoodStandingThreshold}
                    disabled={isSaving}
                  />
                </div>

                <div class="flex flex-col gap-1.5 text-start">
                  <Label for="policy-gpa-warning" class="text-xs font-medium text-foreground">
                    {m.settings_academic_gpa_warning()}
                  </Label>
                  <Input
                    id="policy-gpa-warning"
                    type="number"
                    min="0"
                    max="5"
                    step="0.01"
                    class="h-9 text-xs"
                    bind:value={form.gpaWarningThreshold}
                    disabled={isSaving}
                  />
                </div>
              </div>

              <div class="grid gap-3 sm:grid-cols-2">
                <div class="flex items-center justify-between gap-3 rounded-md border border-border/50 bg-muted/20 px-3 py-2.5">
                  <Label for="policy-exclude-withdrawn" class="text-xs font-medium text-foreground text-start">
                    {m.settings_academic_exclude_withdrawn()}
                  </Label>
                  <Switch
                    id="policy-exclude-withdrawn"
                    checked={form.excludeWithdrawn}
                    onCheckedChange={(checked) => {
                      if (form) form.excludeWithdrawn = checked;
                    }}
                    disabled={isSaving}
                  />
                </div>

                <div class="flex items-center justify-between gap-3 rounded-md border border-border/50 bg-muted/20 px-3 py-2.5">
                  <Label for="policy-enrollment-auto-close" class="text-xs font-medium text-foreground text-start">
                    {m.settings_academic_enrollment_auto_close()}
                  </Label>
                  <Switch
                    id="policy-enrollment-auto-close"
                    checked={form.enrollmentAutoClose}
                    onCheckedChange={(checked) => {
                      if (form) form.enrollmentAutoClose = checked;
                    }}
                    disabled={isSaving}
                  />
                </div>

                <div class="flex items-center justify-between gap-3 rounded-md border border-border/50 bg-muted/20 px-3 py-2.5">
                  <Label for="policy-grade-entry-auto-close" class="text-xs font-medium text-foreground text-start">
                    {m.settings_academic_grade_entry_auto_close()}
                  </Label>
                  <Switch
                    id="policy-grade-entry-auto-close"
                    checked={form.gradeEntryAutoClose}
                    onCheckedChange={(checked) => {
                      if (form) form.gradeEntryAutoClose = checked;
                    }}
                    disabled={isSaving}
                  />
                </div>

                <div class="flex items-center justify-between gap-3 rounded-md border border-border/50 bg-muted/20 px-3 py-2.5">
                  <Label for="policy-grade-edit-after-close" class="text-xs font-medium text-foreground text-start">
                    {m.settings_academic_allow_grade_edit_after_close()}
                  </Label>
                  <Switch
                    id="policy-grade-edit-after-close"
                    checked={form.allowGradeEditAfterClose}
                    onCheckedChange={(checked) => {
                      if (form) form.allowGradeEditAfterClose = checked;
                    }}
                    disabled={isSaving}
                  />
                </div>

                <div class="flex items-center justify-between gap-3 sm:col-span-2 rounded-md border border-border/50 bg-muted/20 px-3 py-2.5">
                  <Label for="policy-grade-edit-approval" class="text-xs font-medium text-foreground text-start">
                    {m.settings_academic_grade_edit_approval()}
                  </Label>
                  <Switch
                    id="policy-grade-edit-approval"
                    checked={form.gradeEditApproval}
                    onCheckedChange={(checked) => {
                      if (form) form.gradeEditApproval = checked;
                    }}
                    disabled={isSaving}
                  />
                </div>
              </div>
            </CardContent>
          </Card>

          <!-- Promotion Rules -->
          <Card class="overflow-hidden border-border/70 shadow-xs">
            <CardContent class="space-y-4 p-5">
              <div class="space-y-1 text-start">
                <h2 class="text-sm font-semibold text-foreground">
                  {m.settings_promo_policy_title()}
                </h2>
                <p class="text-xs text-muted-foreground">
                  {m.settings_promo_policy_desc()}
                </p>
              </div>

              <div class="space-y-3">
                <div class="flex items-center justify-between gap-4 rounded-lg border border-border/70 px-3.5 py-2.5">
                  <Label for="policy-auto-graduate" class="text-xs font-medium text-foreground">
                    {m.settings_promo_auto_graduate()}
                  </Label>
                  <Switch
                    id="policy-auto-graduate"
                    bind:checked={form.autoGraduateFinalLevel}
                    disabled={isSaving}
                  />
                </div>

                <div class="flex items-center justify-between gap-4 rounded-lg border border-border/70 px-3.5 py-2.5">
                  <Label for="policy-promo-attendance" class="text-xs font-medium text-foreground">
                    {m.settings_promo_check_attendance()}
                  </Label>
                  <Switch
                    id="policy-promo-attendance"
                    bind:checked={form.checkAttendanceInPromotion}
                    disabled={isSaving}
                  />
                </div>

                <div class="flex items-center justify-between gap-4 rounded-lg border border-border/70 px-3.5 py-2.5">
                  <Label for="policy-promo-fees" class="text-xs font-medium text-foreground">
                    {m.settings_promo_auto_assess_fees()}
                  </Label>
                  <Switch
                    id="policy-promo-fees"
                    bind:checked={form.autoAssessTargetFees}
                    disabled={isSaving}
                  />
                </div>
              </div>

              <div class="grid gap-4 sm:grid-cols-2">
                <div class="space-y-1.5 text-start">
                  <Label for="policy-financial-clearance" class="text-xs font-medium">
                    {m.settings_promo_financial_clearance()}
                  </Label>
                  <Select
                    type="single"
                    value={form.financialClearanceMode}
                    onValueChange={(value) => {
                      if (form && value) {
                        form.financialClearanceMode = value as FinancialClearanceMode;
                      }
                    }}
                    disabled={isSaving}
                  >
                    <SelectTrigger id="policy-financial-clearance" class="h-9 w-full text-xs">
                      {financialClearanceOptions
                        .find((opt) => opt.value === form?.financialClearanceMode)
                        ?.label() ?? m.settings_promo_clearance_warn()}
                    </SelectTrigger>
                    <SelectContent>
                      {#each financialClearanceOptions as option (option.value)}
                        <SelectItem value={option.value}>{option.label()}</SelectItem>
                      {/each}
                    </SelectContent>
                  </Select>
                </div>

                <div class="space-y-1.5 text-start">
                  <Label for="policy-level-order" class="text-xs font-medium">
                    {m.settings_promo_level_order()}
                  </Label>
                  <Input
                    id="policy-level-order"
                    class="h-9 text-xs"
                    placeholder="G01, G02, G03, ..."
                    bind:value={form.levelProgressionOrder}
                    disabled={isSaving}
                  />
                  <p class="text-[11px] text-muted-foreground">
                    {m.settings_promo_level_order_hint()}
                  </p>
                </div>
              </div>
            </CardContent>
          </Card>

          {#if entityProfile}
            <Card class="overflow-hidden border-border/70 shadow-xs xl:col-span-2">
              <CardContent class="grid grid-cols-1 gap-5 p-6 sm:grid-cols-2 lg:grid-cols-4">
                <div class="space-y-1.5 text-start sm:col-span-2">
                  <Label for="policy-week-starts" class="text-xs font-medium">
                    {m.exams_settings_week_starts_on()}
                  </Label>
                  <Select
                    type="single"
                    value={String(form.weekStartsOn)}
                    onValueChange={(value) => {
                      const day = Number(value);
                      if (form && Number.isInteger(day) && day >= 1 && day <= 7) {
                        form.weekStartsOn = day;
                      }
                    }}
                    disabled={isSaving}
                  >
                    <SelectTrigger id="policy-week-starts" class="h-9 w-full text-xs">
                      {{
                        "7": m.studio_rules_day_sat(),
                        "1": m.studio_rules_day_sun(),
                        "2": m.studio_rules_day_mon(),
                      }[String(form.weekStartsOn)] ?? m.studio_rules_day_sat()}
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="7">{m.studio_rules_day_sat()}</SelectItem>
                      <SelectItem value="1">{m.studio_rules_day_sun()}</SelectItem>
                      <SelectItem value="2">{m.studio_rules_day_mon()}</SelectItem>
                    </SelectContent>
                  </Select>
                </div>

                <div class="space-y-1.5 text-start sm:col-span-2">
                  <Label class="text-xs font-medium">
                    {m.exams_settings_working_days()}
                  </Label>
                  <div class="flex flex-wrap gap-1.5 pt-0.5">
                    {#each [
                      { day: 7, label: m.studio_rules_day_sat },
                      { day: 1, label: m.studio_rules_day_sun },
                      { day: 2, label: m.studio_rules_day_mon },
                      { day: 3, label: m.studio_rules_day_tue },
                      { day: 4, label: m.studio_rules_day_wed },
                      { day: 5, label: m.studio_rules_day_thu },
                      { day: 6, label: m.studio_rules_day_fri },
                    ] as d (d.day)}
                      {@const active = form.workingDays.includes(d.day)}
                      <Button
                        type="button"
                        size="xs"
                        variant={active ? "default" : "outline"}
                        class="h-7 px-2.5 text-[11px]"
                        disabled={isSaving}
                        onclick={() => {
                          if (!form) return;
                          const next = form.workingDays.includes(d.day)
                            ? form.workingDays.filter((x) => x !== d.day)
                            : [...form.workingDays, d.day];
                          if (next.length === 0) return;
                          form.workingDays = next;
                        }}
                      >
                        {d.label()}
                      </Button>
                    {/each}
                  </div>
                </div>

                <div class="space-y-1.5 text-start sm:col-span-2">
                  <Label for="policy-agg-strategy" class="text-xs font-medium">
                    {m.settings_policy_aggregation_strategy()}
                  </Label>
                  <Select
                    type="single"
                    value={form.termAggregationStrategy}
                    onValueChange={(value) => {
                      if (form && value) {
                        form.termAggregationStrategy = value as TermAggregationStrategy;
                      }
                    }}
                    disabled={isSaving}
                  >
                    <SelectTrigger id="policy-agg-strategy" class="h-9 w-full text-xs">
                      {aggregationStrategyOptions
                        .find((opt) => opt.value === form?.termAggregationStrategy)
                        ?.label() ?? m.settings_policy_agg_hybrid()}
                    </SelectTrigger>
                    <SelectContent>
                      {#each aggregationStrategyOptions as option (option.value)}
                        <SelectItem value={option.value}>{option.label()}</SelectItem>
                      {/each}
                    </SelectContent>
                  </Select>
                </div>

                <div class="flex items-center justify-between gap-3 sm:col-span-2">
                  <Label for="policy-grace-enabled" class="text-xs font-medium">
                    {m.settings_policy_grace_enabled()}
                  </Label>
                  <Switch
                    id="policy-grace-enabled"
                    bind:checked={form.graceEnabled}
                    disabled={isSaving}
                  />
                </div>

                {#if form.graceEnabled}
                  <div class="flex flex-col gap-1.5">
                    <Label for="policy-grace-min" class="text-xs font-medium">
                      {m.settings_policy_grace_min_pct()}
                    </Label>
                    <Input
                      id="policy-grace-min"
                      type="number"
                      min="0"
                      max="100"
                      class="h-9 text-xs"
                      bind:value={form.graceMinEligiblePct}
                      disabled={isSaving}
                    />
                  </div>
                  <div class="flex flex-col gap-1.5">
                    <Label for="policy-grace-subj" class="text-xs font-medium">
                      {m.settings_policy_grace_max_subject()}
                    </Label>
                    <Input
                      id="policy-grace-subj"
                      type="number"
                      min="0"
                      class="h-9 text-xs"
                      bind:value={form.graceMaxPerSubject}
                      disabled={isSaving}
                    />
                  </div>
                  <div class="flex flex-col gap-1.5">
                    <Label for="policy-grace-stud" class="text-xs font-medium">
                      {m.settings_policy_grace_max_student()}
                    </Label>
                    <Input
                      id="policy-grace-stud"
                      type="number"
                      min="0"
                      class="h-9 text-xs"
                      bind:value={form.graceMaxPerStudent}
                      disabled={isSaving}
                    />
                  </div>
                  <div class="flex flex-col gap-1.5">
                    <Label for="policy-grace-count" class="text-xs font-medium">
                      {m.settings_policy_grace_max_subjects()}
                    </Label>
                    <Input
                      id="policy-grace-count"
                      type="number"
                      min="0"
                      class="h-9 text-xs"
                      bind:value={form.graceMaxSubjects}
                      disabled={isSaving}
                    />
                  </div>
                {/if}

                <div class="flex items-center justify-between gap-3">
                  <Label for="policy-resit-enabled" class="text-xs font-medium">
                    {m.settings_policy_resit_enabled()}
                  </Label>
                  <Switch
                    id="policy-resit-enabled"
                    bind:checked={form.resitEnabled}
                    disabled={isSaving}
                  />
                </div>

                {#if form.resitEnabled}
                  <div class="flex flex-col gap-1.5">
                    <Label for="policy-max-resit" class="text-xs font-medium">
                      {m.settings_policy_max_resit_subjects()}
                    </Label>
                    <Input
                      id="policy-max-resit"
                      type="number"
                      min="0"
                      class="h-9 text-xs"
                      bind:value={form.maxFailedSubjectsForResit}
                      disabled={isSaving}
                    />
                  </div>

                  <div class="flex flex-col gap-1.5">
                    <Label for="policy-resit-cap" class="text-xs font-medium">
                      {m.settings_policy_resit_cap()}
                    </Label>
                    <Input
                      id="policy-resit-cap"
                      type="number"
                      min="0"
                      max="100"
                      class="h-9 text-xs"
                      bind:value={form.resitScoreCapPct}
                      disabled={isSaving}
                    />
                  </div>
                {/if}

                <div class="flex items-center justify-between gap-3">
                  <Label for="policy-carryover" class="text-xs font-medium">
                    {m.settings_policy_allow_carryover()}
                  </Label>
                  <Switch
                    id="policy-carryover"
                    bind:checked={form.allowCarryover}
                    disabled={isSaving}
                  />
                </div>

                {#if form.allowCarryover}
                  <div class="flex flex-col gap-1.5">
                    <Label for="policy-max-carryover" class="text-xs font-medium">
                      {m.settings_policy_max_carryover()}
                    </Label>
                    <Input
                      id="policy-max-carryover"
                      type="number"
                      min="0"
                      class="h-9 text-xs"
                      bind:value={form.maxCarryoverSubjects}
                      disabled={isSaving}
                    />
                  </div>

                  <div class="flex flex-col gap-1.5">
                    <Label
                      for="policy-max-conditional"
                      class="text-xs font-medium"
                    >
                      {m.settings_policy_max_conditional_subjects()}
                    </Label>
                    <Input
                      id="policy-max-conditional"
                      type="number"
                      min="0"
                      class="h-9 text-xs"
                      bind:value={form.maxFailedSubjectsForConditionalPass}
                      disabled={isSaving}
                    />
                  </div>
                {/if}
              </CardContent>
            </Card>
          {/if}
        </div>
      {:else}
        <div class="rounded-xl border border-destructive/30 bg-card p-6 text-center">
          <p class="text-sm font-semibold text-destructive">
            {m.ui_failed_to_load_academic_policies_838a32()}
          </p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            class="mt-4 h-8 text-xs cursor-pointer"
            onclick={loadSettings}
          >
            {m.common_retry()}
          </Button>
        </div>
      {/if}
    </div>
  </main>

  <SettingsBottomBar
    visible={isDirty}
    {isDirty}
    {isSaving}
    onsave={savePolicy}
    onreset={resetPolicy}
  />
</div>
