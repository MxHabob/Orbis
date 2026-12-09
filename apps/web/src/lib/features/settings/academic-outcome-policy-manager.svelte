<script lang="ts">
import { onMount } from "svelte";
import * as m from "$lib/paraglide/messages";
import { toast } from "@orbis/ui";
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
}

let isLoading = $state(true);
let isSaving = $state(false);
let settings = $state<OrganizationSettingsDto | null>(null);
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

function hydrate(value: OrganizationSettingsDto) {
  const academic = value.academic;
  if (!academic)
    throw new Error("Academic settings were not returned by the API.");
  settings = value;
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
    hydrate(await api.getSettings());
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
    const updatedSettings = await api.updateSettings({
      ...latestSettings,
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
    hydrate(updatedSettings);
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
                      {form.financialClearanceMode === "ignore"
                        ? m.settings_promo_clearance_ignore()
                        : form.financialClearanceMode === "block"
                          ? m.settings_promo_clearance_block()
                          : m.settings_promo_clearance_warn()}
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value="warn">{m.settings_promo_clearance_warn()}</SelectItem>
                      <SelectItem value="block">{m.settings_promo_clearance_block()}</SelectItem>
                      <SelectItem value="ignore">{m.settings_promo_clearance_ignore()}</SelectItem>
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
