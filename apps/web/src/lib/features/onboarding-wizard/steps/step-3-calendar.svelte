<script lang="ts">
import { LoadingIndicator, toast } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type AcademicCalendarDto,
  type AcademicPeriodDto,
  type CalendarDefaultsDto,
} from "$lib/api";
import {
  createacademicCalendarsQuery,
  createPeriodsQuery,
} from "$lib/features/academics/queries";
import {
  createOnboardingDefaultsQuery,
  useOnboardingQueryClient,
} from "../onboarding-queries";
import { formatDate, l } from "$lib/core/i18n";
import { orgContext } from "$lib/stores";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Badge } from "@orbis/ui/badge";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { Calendar } from "@orbis/icons";
import OnboardingSection from "../onboarding-section.svelte";
import { refreshOnboardingState } from "../refresh-onboarding-state";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import DeleteRecordButton from "../components/delete-record-button.svelte";

let { orgId }: { orgId: string } = $props();

const queryClient = useOnboardingQueryClient();
const yearsQuery = createacademicCalendarsQuery(() => orgId);
const periodsQuery = createPeriodsQuery(() => orgId);
const defaultsQuery = createOnboardingDefaultsQuery(() => orgId);

const years = $derived(yearsQuery.data ?? []);
const periods = $derived(periodsQuery.data ?? []);
const backendDefaults = $derived(defaultsQuery.data ?? null);
const isLoading = $derived(
  yearsQuery.isLoading || periodsQuery.isLoading || defaultsQuery.isLoading,
);

let isSubmittingYear = $state(false);
let isSubmittingPeriod = $state(false);
let isUpdatingRecord = $state(false);

// Academic Year Form
let yearName = $state("");
let yearNameAr = $state("");
let yearStartDate = $state("");
let yearEndDate = $state("");
let hydratedDefaults = $state(false);
let hydratedBackendDefaults = $state(false);

// Selected Year & Period Form
let selectedYearId = $state("");
let periodName = $state("");
let periodNameAr = $state("");
let periodCode = $state("");
let periodStartDate = $state("");
let periodEndDate = $state("");
let periodType = $state("semester");
let periodKind = $state("teaching");
let periodParentId = $state("");

const selectedYear = $derived(
  years.find((year) => String(year.id) === selectedYearId) ?? null,
);
const yearPeriods = $derived(
  periods.filter((p) => String(p.year_id) === selectedYearId),
);

function toDateTimeInput(value: string) {
  if (!value) return "";
  const normalized = value.includes("T") ? value : `${value}T08:00:00Z`;
  const date = new Date(normalized);
  if (Number.isNaN(date.getTime())) return "";
  const local = new Date(date.getTime() - date.getTimezoneOffset() * 60_000);
  return local.toISOString().slice(0, 16);
}

function toApiDateTime(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    throw new Error(m.onboarding_step3_year_err_dates());
  }
  return date.toISOString();
}

function getFallbackYearRange() {
  const now = new Date();
  const startYear =
    now.getMonth() >= 5 ? now.getFullYear() : now.getFullYear() - 1;
  const endYear = startYear + 1;
  return {
    name: `${startYear}-${endYear}`,
    nameAr: `العام الدراسي ${startYear}-${endYear}`,
    start: `${startYear}-09-01T08:00`,
    end: `${endYear}-06-30T14:00`,
  };
}

function applyBackendDefaults(defaults?: CalendarDefaultsDto | null) {
  const fallback = getFallbackYearRange();
  yearName = defaults?.suggested_name || fallback.name;
  yearNameAr = defaults?.suggested_name_ar || fallback.nameAr;
  yearStartDate = toDateTimeInput(defaults?.start_date || fallback.start);
  yearEndDate = toDateTimeInput(defaults?.end_date || fallback.end);
}

$effect(() => {
  if (years.length > 0 && !selectedYearId) {
    const active = years.find((y) => y.status === "active");
    selectedYearId = String((active ?? years[0]).id);
  }
});

$effect(() => {
  if (
    !hydratedBackendDefaults &&
    !isLoading &&
    years.length === 0 &&
    backendDefaults
  ) {
    hydratedBackendDefaults = true;
    hydratedDefaults = true;
    applyBackendDefaults(backendDefaults);
  } else if (
    !hydratedDefaults &&
    !isLoading &&
    years.length === 0 &&
    !yearName &&
    !yearNameAr
  ) {
    hydratedDefaults = true;
    applyBackendDefaults(null);
  }
});

$effect(() => {
  if (selectedYear && !periodStartDate && !periodEndDate) {
    const yearStart = toDateTimeInput(selectedYear.start_date);
    const yearEnd = toDateTimeInput(selectedYear.end_date);
    if (yearPeriods.length === 0) {
      periodStartDate = yearStart;
      periodEndDate = yearEnd;
    } else {
      const lastEnd = yearPeriods
        .map((p) => toDateTimeInput(p.end_date))
        .filter(Boolean)
        .sort()
        .pop();
      periodStartDate = lastEnd || yearStart;
      periodEndDate = yearEnd;
    }
  }
});

async function invalidateCalendar() {
  await queryClient.invalidateQueries({ queryKey: queryKeys.calendar.all });
  await refreshOnboardingState(orgId, m.common_action_failed());
}

async function handleCreateYear() {
  if (!yearName.trim() && !yearNameAr.trim()) {
    toast.error(m.onboarding_step3_year_err_name());
    return;
  }
  if (!yearStartDate || !yearEndDate || yearEndDate <= yearStartDate) {
    toast.error(m.onboarding_step3_year_err_dates());
    return;
  }

  const isFirstYear = years.length === 0;
  isSubmittingYear = true;
  try {
    const created = await api.createacademicCalendar({
      name: yearName.trim() || yearNameAr.trim(),
      name_ar: yearNameAr.trim() || undefined,
      start_date: toApiDateTime(yearStartDate),
      end_date: toApiDateTime(yearEndDate),
    });
    selectedYearId = String(created.id);

    if (isFirstYear) {
      await api.activateacademicCalendar(String(created.id)).catch(() => null);
      await api
        .onboardingProvisionDefaults(
          {
            calendar_id: String(created.id),
            provision_hijri_school_calendar: orgContext.isSchool,
            provision_assessment_scheme: true,
            provision_time_slots: true,
            hijri_start_year: backendDefaults?.hijri_start_year,
            hijri_start_month: backendDefaults?.hijri_start_month,
            hijri_start_day: backendDefaults?.hijri_start_day,
            hijri_month_lengths: backendDefaults?.hijri_month_lengths,
          },
          orgId,
        )
        .catch(() => null);
    }

    yearName = "";
    yearNameAr = "";
    yearStartDate = "";
    yearEndDate = "";
    await invalidateCalendar();
    toast.success(m.onboarding_step3_year_created_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmittingYear = false;
  }
}

async function handleGenerateDefaultPeriods() {
  if (!selectedYear) {
    toast.error(m.onboarding_step3_period_err_year());
    return;
  }

  isSubmittingPeriod = true;
  try {
    await api.onboardingProvisionDefaults(
      {
        calendar_id: String(selectedYear.id),
        provision_hijri_school_calendar: orgContext.isSchool,
        provision_assessment_scheme: true,
        provision_time_slots: true,
        hijri_start_year: backendDefaults?.hijri_start_year,
        hijri_start_month: backendDefaults?.hijri_start_month,
        hijri_start_day: backendDefaults?.hijri_start_day,
        hijri_month_lengths: backendDefaults?.hijri_month_lengths,
      },
      orgId,
    );
    await invalidateCalendar();
    toast.success(m.onboarding_step3_periods_generated_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmittingPeriod = false;
  }
}

async function handleCreatePeriod() {
  if (!selectedYearId) {
    toast.error(m.onboarding_step3_period_err_year());
    return;
  }
  if (!periodName.trim() && !periodNameAr.trim()) {
    toast.error(m.onboarding_step3_year_err_name());
    return;
  }
  if (!periodStartDate || !periodEndDate || periodEndDate <= periodStartDate) {
    toast.error(m.onboarding_step3_year_err_dates());
    return;
  }

  isSubmittingPeriod = true;
  try {
    await api.createAcademicPeriod({
      year_id: selectedYearId,
      parent_id: periodParentId || undefined,
      name: periodName.trim() || periodNameAr.trim(),
      name_ar: periodNameAr.trim() || undefined,
      period_type: periodType,
      period_kind: periodKind,
      code: periodCode.trim() || undefined,
      start_date: toApiDateTime(periodStartDate),
      end_date: toApiDateTime(periodEndDate),
    });
    periodName = "";
    periodNameAr = "";
    periodCode = "";
    periodStartDate = "";
    periodEndDate = "";
    periodParentId = "";
    await invalidateCalendar();
    toast.success(m.onboarding_step3_periods_generated_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isSubmittingPeriod = false;
  }
}

async function transitionYear(
  year: AcademicCalendarDto,
  action: "activate" | "close",
) {
  isUpdatingRecord = true;
  try {
    if (action === "activate") {
      await api.activateacademicCalendar(String(year.id));
    } else {
      await api.closeacademicCalendar(String(year.id));
    }
    await invalidateCalendar();
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isUpdatingRecord = false;
  }
}

async function deletePeriod(period: AcademicPeriodDto) {
  await api.deleteAcademicPeriod(String(period.id));
  await invalidateCalendar();
}
</script>

<div class="space-y-5">
  {#if isLoading}
    <div class="flex items-center justify-center gap-2 p-12 text-sm text-muted-foreground">
      <LoadingIndicator size={16} class="size-4 text-primary" />
      <span>{m.common_control_loading()}</span>
    </div>
  {:else}
    <!-- Section 1: Academic Year -->
    <OnboardingSection
      title={m.onboarding_step3_year_title()}
      description={m.onboarding_step3_year_desc()}
      badge={years.length > 0 ? `${years.length}` : undefined}
      isComplete={years.length > 0}
    >
      <div class="space-y-4">
        <div class="grid gap-3 sm:grid-cols-2">
          <div class="sm:col-span-2">
            <BilingualNameFields
              arId="onboarding-year-name-ar"
              enId="onboarding-year-name-en"
              arLabel={m.onboarding_step3_year_name_ar()}
              enLabel={m.onboarding_step3_year_name_en()}
              bind:arValue={yearNameAr}
              bind:enValue={yearName}
              arPlaceholder={m.onboarding_step3_year_name_ar_placeholder()}
              enPlaceholder={backendDefaults?.suggested_name || "2026-2027"}
              kind="label"
              requestSuggestion={suggestLocalTranslation}
              replaceUneditedInitialValues
              disabled={isSubmittingYear}
              loadingMessage={m.bilingual_entry_loading()}
              failureMessage={m.bilingual_entry_failure()}
            />
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-year-start" class="text-xs font-medium">
              {m.onboarding_step3_start_date()}
            </Label>
            <Input
              id="onboarding-year-start"
              type="datetime-local"
              bind:value={yearStartDate}
            />
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-year-end" class="text-xs font-medium">
              {m.onboarding_step3_end_date()}
            </Label>
            <Input
              id="onboarding-year-end"
              type="datetime-local"
              bind:value={yearEndDate}
            />
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-2">
          {#if backendDefaults}
            <Button
              type="button"
              variant="outline"
              size="sm"
              class="text-xs"
              onclick={() => applyBackendDefaults(backendDefaults)}
            >
              {m.onboarding_step3_suggest_year_btn()}
            </Button>
          {:else}
            <span></span>
          {/if}
          <Button
            variant="default"
            size="sm"
            disabled={isSubmittingYear || (!yearName.trim() && !yearNameAr.trim())}
            onclick={handleCreateYear}
            class="text-xs font-semibold"
          >
            {isSubmittingYear ? m.onboarding_step3_creating_btn() : m.onboarding_step3_create_year_btn()}
          </Button>
        </div>

        {#if years.length > 0}
          <div class="space-y-2 border-t border-border/50 pt-4">
            <span class="text-xs font-semibold text-muted-foreground">
              {m.onboarding_step3_configured_years()}
            </span>
            <div class="divide-y divide-border/40 overflow-hidden rounded-md border border-border/60 bg-background">
              {#each years as yr (yr.id)}
                <div class="flex flex-wrap items-center justify-between gap-2 p-2.5 text-xs">
                  <div class="flex min-w-0 items-center gap-2.5">
                    <span class="flex size-7 shrink-0 items-center justify-center rounded-md bg-primary/10 text-primary">
                      <Calendar size={14} />
                    </span>
                    <div class="min-w-0">
                      <div class="truncate font-medium text-foreground">
                        {l(yr.name_ar, yr.name)}
                      </div>
                      <div class="font-sans tabular-nums text-[11px] text-muted-foreground">
                        {formatDate(yr.start_date)} — {formatDate(yr.end_date)}
                      </div>
                    </div>
                  </div>
                  <div class="flex items-center gap-2">
                    <Badge
                      variant={yr.status === "active" ? "info" : "secondary"}
                      class="text-[10px] {yr.status === 'active' ? 'border-emerald-500/20 bg-emerald-500/10 text-emerald-600 dark:text-emerald-400' : ''}"
                    >
                      {yr.status === "active"
                        ? m.academic_calendar_active_badge()
                        : yr.status}
                    </Badge>
                    {#if yr.status !== "active"}
                      <Button
                        variant="ghost"
                        size="sm"
                        class="h-7 px-2 text-xs text-emerald-600 dark:text-emerald-400"
                        disabled={isUpdatingRecord}
                        onclick={() => transitionYear(yr, "activate")}
                      >
                        {m.academic_calendars_activate_btn()}
                      </Button>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    </OnboardingSection>

    <!-- Section 2: Academic Periods & Country Profile Defaults -->
    <OnboardingSection
      title={m.onboarding_step3_periods_title()}
      description={m.onboarding_step3_periods_desc()}
      badge={yearPeriods.length > 0 ? `${yearPeriods.length}` : undefined}
      isComplete={periods.length > 0}
    >
      <div class="space-y-4">
        {#if backendDefaults && selectedYear}
          <div class="flex flex-wrap items-center justify-between gap-3 border-b border-border/50 pb-4">
            <div class="space-y-0.5">
              <p class="text-xs font-semibold text-foreground">
                {m.onboarding_step3_default_periods_btn()}
              </p>
              <p class="text-[11px] text-muted-foreground">
                {m.onboarding_step3_default_periods_desc()}
              </p>
            </div>
            <Button
              type="button"
              variant="lime"
              size="sm"
              disabled={isSubmittingPeriod || !selectedYearId}
              onclick={handleGenerateDefaultPeriods}
              class="h-8 px-3 text-xs font-semibold"
            >
              {isSubmittingPeriod
                ? m.onboarding_step3_creating_btn()
                : m.onboarding_step3_default_periods_btn()}
            </Button>
          </div>
        {/if}

        <div class="grid gap-3 sm:grid-cols-2">
          <div class="sm:col-span-2">
            <BilingualNameFields
              arId="onboarding-period-name-ar"
              enId="onboarding-period-name-en"
              arLabel={m.onboarding_step3_year_name_ar()}
              enLabel={m.onboarding_step3_year_name_en()}
              bind:arValue={periodNameAr}
              bind:enValue={periodName}
              arPlaceholder={m.onboarding_step3_year_name_ar_placeholder()}
              enPlaceholder="First Term"
              kind="label"
              requestSuggestion={suggestLocalTranslation}
              replaceUneditedInitialValues
              disabled={isSubmittingPeriod}
              loadingMessage={m.bilingual_entry_loading()}
              failureMessage={m.bilingual_entry_failure()}
            />
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-period-code" class="text-xs font-medium">
              {m.onboarding_step3_code()}
            </Label>
            <Input id="onboarding-period-code" bind:value={periodCode} placeholder="T1" class="font-mono text-xs" />
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-period-type" class="text-xs font-medium">
              {m.onboarding_academic_period_type()}
            </Label>
            <Select
              type="single"
              value={periodType}
              onValueChange={(value) => { if (value) periodType = value; }}
            >
              <SelectTrigger id="onboarding-period-type" class="w-full">
                <span>{periodType}</span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="semester">{m.periods_type_semester()}</SelectItem>
                <SelectItem value="term">{m.periods_type_term()}</SelectItem>
                <SelectItem value="month">{m.periods_type_month()}</SelectItem>
                <SelectItem value="summer">{m.periods_type_summer()}</SelectItem>
              </SelectContent>
            </Select>
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-period-start" class="text-xs font-medium">
              {m.onboarding_step3_start_date()}
            </Label>
            <Input id="onboarding-period-start" type="datetime-local" bind:value={periodStartDate} />
          </div>
          <div class="space-y-1.5">
            <Label for="onboarding-period-end" class="text-xs font-medium">
              {m.onboarding_step3_end_date()}
            </Label>
            <Input id="onboarding-period-end" type="datetime-local" bind:value={periodEndDate} />
          </div>
        </div>

        <div class="flex justify-end">
          <Button
            variant="default"
            size="sm"
            disabled={isSubmittingPeriod || !selectedYearId || (!periodName.trim() && !periodNameAr.trim())}
            onclick={handleCreatePeriod}
            class="text-xs font-semibold"
          >
            {isSubmittingPeriod ? m.onboarding_step3_creating_btn() : m.settings_periods_add()}
          </Button>
        </div>

        {#if yearPeriods.length > 0}
          <div class="space-y-2 border-t border-border/50 pt-4">
            <span class="text-xs font-semibold text-muted-foreground">
              {m.academic_calendars_child_periods_title()} ({yearPeriods.length})
            </span>
            <div class="grid gap-2 sm:grid-cols-2">
              {#each yearPeriods as p (p.id)}
                <div class="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-background p-2.5 text-xs">
                  <div class="min-w-0">
                    <div class="truncate font-medium text-foreground">
                      {l(p.name_ar, p.name)}
                    </div>
                    <div class="font-sans tabular-nums text-[10px] text-muted-foreground">
                      {formatDate(p.start_date)} — {formatDate(p.end_date)}
                    </div>
                  </div>
                  <div class="flex shrink-0 items-center gap-1.5">
                    {#if p.code}
                      <Badge variant="outline" class="font-mono text-[10px]">{p.code}</Badge>
                    {/if}
                    <DeleteRecordButton label={l(p.name_ar, p.name) || ""} onDelete={() => deletePeriod(p)} />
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
