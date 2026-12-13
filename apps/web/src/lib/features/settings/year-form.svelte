<!--
@component YearForm
Standard form for creating or editing an Academic Year.
Uses FormController, BilingualNameFields, and shared UI components.
-->
<script lang="ts">
import { z } from "zod";
import { untrack } from "svelte";
import {
  api,
  extractErrorMessage,
  queryClient,
  queryKeys,
  type AcademicCalendarDto,
  type CalendarDefaultsDto,
} from "$lib/api";
import * as m from "$lib/paraglide/messages";
import { academicContext, orgContext } from "$lib/stores";
import { createOnboardingDefaultsQuery } from "$lib/features/onboarding-wizard/onboarding-queries";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { FormField } from "@orbis/ui";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import { FormController } from "$lib/shared/forms/form-controller.svelte";

let {
  orgId,
  year = null,
  existingYears = [],
  onSuccess,
  onCancel,
}: {
  orgId: string;
  year?: AcademicCalendarDto | null;
  existingYears?: AcademicCalendarDto[];
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const isEdit = $derived(!!year);
const defaultsQuery = createOnboardingDefaultsQuery(() =>
  isEdit ? "" : orgId,
);
const backendDefaults = $derived(defaultsQuery.data ?? null);

let suggestedHijriStartYear = $state<number | undefined>(undefined);
let hydratedSuggestion = $state(false);

// Preset next school year dates by default if new
const currentYearNum = new Date().getFullYear();
const defaultStartDate = `${currentYearNum}-09-01`;
const defaultEndDate = `${currentYearNum + 1}-06-30`;

const form = untrack(
  () =>
    new FormController({
      schema: z.object({
        name: z.string(),
        name_ar: z.string(),
        start_date: z.string(),
        end_date: z.string(),
        notes: z.string(),
      }),
      initialValues: {
        name:
          year?.name ||
          m.year_sheet_academic_year_name(
            { startYear: currentYearNum, endYear: currentYearNum + 1 },
            { locale: "en" },
          ),
        name_ar:
          year?.name_ar ||
          m.year_sheet_academic_year_name(
            { startYear: currentYearNum, endYear: currentYearNum + 1 },
            { locale: "ar" },
          ),
        start_date: year?.start_date
          ? year.start_date.slice(0, 10)
          : defaultStartDate,
        end_date: year?.end_date ? year.end_date.slice(0, 10) : defaultEndDate,
        notes: year?.notes || "",
      },
    }),
);

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

function addYearsIsoDate(isoDate: string, yearsToAdd: number): string {
  const date = new Date(`${isoDate.slice(0, 10)}T00:00:00Z`);
  if (Number.isNaN(date.getTime())) return isoDate.slice(0, 10);
  date.setUTCFullYear(date.getUTCFullYear() + yearsToAdd);
  return date.toISOString().slice(0, 10);
}

function buildSuggestedNextYear(defaults: CalendarDefaultsDto | null): {
  name: string;
  nameAr: string;
  startDate: string;
  endDate: string;
  hijriStartYear?: number;
} {
  const sortedYears = [...existingYears]
    .filter((y) => y.start_date && y.end_date)
    .sort(
      (a, b) => new Date(b.end_date).getTime() - new Date(a.end_date).getTime(),
    );
  const latestYear = sortedYears[0];

  if (!latestYear && defaults) {
    return {
      name: defaults.suggested_name,
      nameAr: defaults.suggested_name_ar,
      startDate: defaults.start_date.slice(0, 10),
      endDate: defaults.end_date.slice(0, 10),
      hijriStartYear: defaults.hijri_start_year,
    };
  }

  const now = new Date();
  const fallbackStartYear =
    now.getMonth() >= 5 ? now.getFullYear() : now.getFullYear() - 1;
  let baseStart =
    defaults?.start_date.slice(0, 10) || `${fallbackStartYear}-09-01`;
  let baseEnd =
    defaults?.end_date.slice(0, 10) || `${fallbackStartYear + 1}-06-30`;

  if (latestYear) {
    const latestEndMs = new Date(latestYear.end_date).getTime();
    let candidateStart = baseStart;
    let candidateEnd = baseEnd;
    let guard = 0;
    while (
      new Date(`${candidateStart}T00:00:00Z`).getTime() <= latestEndMs &&
      guard < 20
    ) {
      guard += 1;
      candidateStart = addYearsIsoDate(baseStart, guard);
      candidateEnd = addYearsIsoDate(baseEnd, guard);
    }
    baseStart = candidateStart;
    baseEnd = candidateEnd;
  }

  const startYear = new Date(`${baseStart}T00:00:00Z`).getUTCFullYear();
  const endYear = new Date(`${baseEnd}T00:00:00Z`).getUTCFullYear();
  const baseDefaultsStartYear = defaults
    ? new Date(`${defaults.start_date.slice(0, 10)}T00:00:00Z`).getUTCFullYear()
    : startYear;
  const hijriStartYear =
    defaults?.hijri_start_year != null
      ? defaults.hijri_start_year + (startYear - baseDefaultsStartYear)
      : undefined;

  if (defaults && startYear === baseDefaultsStartYear) {
    return {
      name: defaults.suggested_name,
      nameAr: defaults.suggested_name_ar,
      startDate: baseStart,
      endDate: baseEnd,
      hijriStartYear,
    };
  }

  if (orgContext.isSchool && hijriStartYear != null) {
    return {
      name: `${hijriStartYear} AH / ${startYear}-${endYear}`,
      nameAr: `العام الدراسي ${hijriStartYear} هـ / ${startYear}-${endYear} م`,
      startDate: baseStart,
      endDate: baseEnd,
      hijriStartYear,
    };
  }

  return {
    name: m.year_sheet_academic_year_name(
      { startYear, endYear },
      { locale: "en" },
    ),
    nameAr: m.year_sheet_academic_year_name(
      { startYear, endYear },
      { locale: "ar" },
    ),
    startDate: baseStart,
    endDate: baseEnd,
    hijriStartYear,
  };
}

function applySuggestedNextYear() {
  const suggestion = buildSuggestedNextYear(backendDefaults);
  form.values.name = suggestion.name;
  form.values.name_ar = suggestion.nameAr;
  form.values.start_date = suggestion.startDate;
  form.values.end_date = suggestion.endDate;
  suggestedHijriStartYear = suggestion.hijriStartYear;
}

$effect(() => {
  if (!isEdit && !hydratedSuggestion && !defaultsQuery.isLoading) {
    hydratedSuggestion = true;
    applySuggestedNextYear();
  }
});

function validateCustom(): string | null {
  const s = new Date(form.values.start_date);
  const e = new Date(form.values.end_date);
  if (s >= e) {
    return m.year_sheet_validation_order();
  }
  for (const y of existingYears) {
    if (isEdit && y.id === year?.id) continue;
    const ys = new Date(y.start_date);
    const ye = new Date(y.end_date);
    if (s < ye && e > ys) {
      return m.year_sheet_validation_overlap();
    }
  }
  return null;
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const customErr = validateCustom();
  if (customErr) {
    toast.error(customErr);
    return;
  }

  const submitted = await form.submit(async (payload) => {
    const name = payload.name || payload.name_ar;
    if (!name) throw new Error(m.year_sheet_validation_name());

    if (isEdit && year?.id) {
      await api.updateacademicCalendar(year.id, {
        name,
        name_ar: payload.name_ar || undefined,
        start_date: new Date(payload.start_date).toISOString(),
        end_date: new Date(payload.end_date).toISOString(),
        notes: payload.notes || undefined,
      });
      toast.success(m.year_sheet_updated_success());
    } else {
      const isFirstYear = existingYears.length === 0;
      const created = await api.createacademicCalendar({
        name,
        name_ar: payload.name_ar || undefined,
        start_date: new Date(payload.start_date).toISOString(),
        end_date: new Date(payload.end_date).toISOString(),
      });
      if (isFirstYear) {
        await api
          .activateacademicCalendar(String(created.id))
          .catch(() => null);
      }
      await api
        .onboardingProvisionDefaults(
          {
            calendar_id: String(created.id),
            provision_hijri_school_calendar: orgContext.isSchool,
            provision_assessment_scheme: true,
            provision_time_slots: true,
            hijri_start_year:
              suggestedHijriStartYear ?? backendDefaults?.hijri_start_year,
            hijri_start_month: backendDefaults?.hijri_start_month,
            hijri_start_day: backendDefaults?.hijri_start_day,
            hijri_month_lengths: backendDefaults?.hijri_month_lengths,
          },
          orgId,
        )
        .catch((err) => {
          toast.error(extractErrorMessage(err));
          return null;
        });
      await queryClient.invalidateQueries({ queryKey: queryKeys.calendar.all });
      toast.success(m.year_sheet_created_success());
    }
    await academicContext.resolveContext(orgId);
  });

  if (submitted) {
    onSuccess();
  } else if (form.formError) {
    toast.error(form.formError);
  }
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden gap-0 font-sans">
  <SheetHeader class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0">
    <SheetTitle class="text-base font-bold text-foreground">
      {isEdit ? m.year_sheet_edit_title() : m.year_sheet_create_title()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide text-start">
    <!-- Bilingual Name Fields -->
    <BilingualNameFields
      arId="year_name_ar"
      enId="year_name_en"
      arLabel={m.year_sheet_name_ar()}
      enLabel={m.year_sheet_name_en()}
      bind:arValue={form.values.name_ar}
      bind:enValue={form.values.name}
      arPlaceholder={m.year_sheet_name_ar_placeholder()}
      enPlaceholder="e.g. Academic Year 2026/2027"
      arError={fieldError("name_ar")}
      enError={fieldError("name")}
      onArBlur={() => form.markTouched("name_ar")}
      onEnBlur={() => form.markTouched("name")}
      kind="label"
      requestSuggestion={suggestLocalTranslation}
      arRequired
      disabled={form.isSubmitting}
      loadingMessage={m.bilingual_entry_loading()}
      failureMessage={m.bilingual_entry_failure()}
    />

    <!-- Date Range Fields -->
    <div class="grid grid-cols-2 gap-3">
      <FormField id="year_start_date" label={m.year_sheet_start_date()} error={fieldError("start_date")} required>
        {#snippet children()}
          <Input
            id="year_start_date"
            type="date"
            bind:value={form.values.start_date}
            onblur={() => form.markTouched("start_date")}
            aria-invalid={Boolean(fieldError("start_date"))}
            class="text-xs h-8 bg-card border-border/60 font-mono"
            required
          />
        {/snippet}
      </FormField>

      <FormField id="year_end_date" label={m.year_sheet_end_date()} error={fieldError("end_date")} required>
        {#snippet children()}
          <Input
            id="year_end_date"
            type="date"
            bind:value={form.values.end_date}
            onblur={() => form.markTouched("end_date")}
            aria-invalid={Boolean(fieldError("end_date"))}
            class="text-xs h-8 bg-card border-border/60 font-mono"
            required
          />
        {/snippet}
      </FormField>
    </div>

    <!-- Notes -->
    <FormField id="year_notes" label={m.year_sheet_notes()}>
      {#snippet children()}
        <Input
          id="year_notes"
          type="text"
          bind:value={form.values.notes}
          placeholder={m.year_sheet_notes_placeholder()}
          class="text-xs h-8 bg-card border-border/60"
        />
      {/snippet}
    </FormField>
  </div>

  <!-- Form Footer Actions -->
  <div class="px-6 py-3 border-t border-border/40 flex flex-wrap items-center justify-between gap-2 shrink-0 bg-background/50">
    {#if !isEdit}
      <Button
        type="button"
        variant="outline"
        size="sm"
        class="text-xs h-8 shrink-0"
        onclick={applySuggestedNextYear}
        disabled={defaultsQuery.isLoading || form.isSubmitting}
      >
        {m.onboarding_step3_suggest_year_btn()}
      </Button>
    {:else}
      <span></span>
    {/if}
    <div class="flex items-center gap-2 ms-auto">
      <Button
        type="button"
        variant="ghost"
        onclick={onCancel}
        disabled={form.isSubmitting}
        class="text-xs h-8 px-3"
      >
        {m.common_action_cancel()}
      </Button>
      <Button
        type="submit"
        variant="lime"
        class="text-xs h-8 px-4 font-semibold"
        disabled={form.isSubmitting}
      >
        {form.isSubmitting
          ? m.year_sheet_saving()
          : isEdit
            ? m.year_sheet_update_btn()
            : m.year_sheet_create_btn()}
      </Button>
    </div>
  </div>
</form>
