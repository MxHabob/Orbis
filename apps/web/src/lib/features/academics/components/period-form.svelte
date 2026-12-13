<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { untrack } from "svelte";
import { api, queryKeys } from "$lib/api";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import { toast } from "@orbis/ui";
import { createPeriodInputSchema } from "@orbis/schemas";
import { FormController } from "$lib/shared/forms/form-controller.svelte";
import { FormField } from "@orbis/ui";
import { ChevronRight } from "@orbis/icons";
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from "@orbis/ui/accordion";
import {
  createacademicCalendarsQuery,
  createPeriodsQuery,
} from "$lib/features/academics/queries";
import AssessmentSchemeSelect from "$lib/features/academics/components/assessment-scheme-select.svelte";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";

let {
  orgId,
  period = null,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  period?: {
    id: string;
    year_id?: string | null;
    name?: string | null;
    name_ar?: string | null;
    code?: string | null;
    period_type?: string | null;
    parent_id?: string | null;
    period_id?: string | null;
    start_date?: string | null;
    end_date?: string | null;
    grade_entry_starts_at?: string | null;
    grade_entry_ends_at?: string | null;
    assessment_scheme_id?: string | null;
  } | null;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const isEdit = $derived(!!period);

const yearsQuery = createacademicCalendarsQuery(() => orgId);
const yearsList = $derived(yearsQuery.data ?? []);

const periodsQuery = createPeriodsQuery(() => orgId);
const periodsList = $derived(
  (periodsQuery.data ?? []).filter(
    (p: any) => !isEdit || String(p.id) !== String(period?.id),
  ),
);

const form = untrack(
  () =>
    new FormController({
      initialValues: {
        year_id: period?.year_id || "",
        name: period?.name || "",
        name_ar: period?.name_ar || "",
        code: period?.code || "",
        period_type: period?.period_type || (period?.year_id ? "term" : "year"),
        parent_id: period?.parent_id || period?.period_id || "",
        start_date: period?.start_date
          ? String(period.start_date).slice(0, 10)
          : "",
        end_date: period?.end_date ? String(period.end_date).slice(0, 10) : "",
        grade_entry_starts_at: period?.grade_entry_starts_at
          ? String(period.grade_entry_starts_at).slice(0, 10)
          : "",
        grade_entry_ends_at: period?.grade_entry_ends_at
          ? String(period.grade_entry_ends_at).slice(0, 10)
          : "",
        assessment_scheme_id: period?.assessment_scheme_id || "",
      },
      schema: createPeriodInputSchema,
    }),
);
const selectedParentPeriod = $derived(
  periodsList.find((p) => String(p.id) === form.values.parent_id),
);

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

const periodTypeLabels = $derived({
  year: m.common_cycle_form_type_year(),
  annual: m.common_period_type_annual(),
  term: m.common_period_form_type_term(),
});

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const submitted = await form.submit(async (payload) => {
    if (isEdit && period) {
      if (payload.period_type === "year") {
        await api.updateacademicCalendar(period.id, {
          name: payload.name || payload.name_ar || "",
          name_ar: payload.name_ar || payload.name || undefined,
          start_date: new Date(payload.start_date).toISOString(),
          end_date: new Date(payload.end_date).toISOString(),
        });
      } else {
        await api.updateAcademicPeriod(period.id, {
          name: payload.name || payload.name_ar || "",
          name_ar: payload.name_ar || payload.name || undefined,
          start_date: new Date(payload.start_date).toISOString(),
          end_date: new Date(payload.end_date).toISOString(),
          grade_entry_starts_at: form.values.grade_entry_starts_at
            ? new Date(form.values.grade_entry_starts_at).toISOString()
            : undefined,
          grade_entry_ends_at: form.values.grade_entry_ends_at
            ? new Date(form.values.grade_entry_ends_at).toISOString()
            : undefined,
          assessment_scheme_id: form.values.assessment_scheme_id || null,
        });
      }
      toast.success(m.common_action_save());
    } else {
      if (payload.period_type === "year") {
        const yearReq = {
          name: payload.name || payload.name_ar || "",
          name_ar: payload.name_ar || payload.name || undefined,
          start_date: new Date(payload.start_date).toISOString(),
          end_date: new Date(payload.end_date).toISOString(),
          assessment_scheme_id: form.values.assessment_scheme_id || undefined,
        };
        await api.createacademicCalendar(yearReq);
        toast.success(m.common_action_save());
      } else {
        const selectedYearId =
          form.values.year_id ||
          (yearsList[0]?.id ? String(yearsList[0].id) : "");
        if (!selectedYearId) {
          throw new Error(m.shared_ui_academic_calendar_required_for_period());
        }
        const periodReq = {
          year_id: selectedYearId,
          parent_id: payload.parent_id || undefined,
          name: payload.name || payload.name_ar || "",
          name_ar: payload.name_ar || payload.name || undefined,
          period_type: payload.period_type,
          start_date: new Date(payload.start_date).toISOString(),
          end_date: new Date(payload.end_date).toISOString(),
          assessment_scheme_id: form.values.assessment_scheme_id || undefined,
        };
        await api.createAcademicPeriod(periodReq);
        toast.success(m.common_period_form_success());
      }
    }
  });
  if (submitted) onSuccess();
  else if (form.formError) toast.error(form.formError);
  else if (Object.keys(form.errors).length > 0)
    toast.error(m.common_period_form_error_dates_required());
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden gap-0">
  <SheetHeader class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0">
    <SheetTitle class="text-xl font-bold text-foreground">
      {isEdit ? m.common_action_edit() : m.common_period_form_title_create()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 scrollbar-hide text-start">
    <Accordion type="multiple" value={["identity", "schedule"]} class="flex flex-col gap-2">
      <AccordionItem value="identity" class="rounded-lg">
        <AccordionTrigger class="text-sm font-semibold hover:no-underline">{m.common_user_form_name_en()}</AccordionTrigger>
        <AccordionContent>
    <BilingualNameFields
      arId="per_name_ar"
      enId="per_name_en"
      arLabel={m.common_cycle_form_name()}
      enLabel={m.common_user_form_name_en()}
      bind:arValue={form.values.name_ar}
      bind:enValue={form.values.name}
      arPlaceholder={m.common_period_form_name_placeholder()}
      enPlaceholder={m.common_period_form_name_en_placeholder()}
      arError={fieldError("name_ar")}
      enError={fieldError("name")}
      onArBlur={() => form.markTouched("name_ar")}
      onEnBlur={() => form.markTouched("name")}
      kind="label"
      requestSuggestion={suggestLocalTranslation}
      enRequired
      disabled={form.isSubmitting}
      loadingMessage={m.bilingual_entry_loading()}
      failureMessage={m.bilingual_entry_failure()}
    />

    <!-- Type & Parent -->
    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
      <FormField id="per_type" label={m.common_word_type()} error={fieldError("period_type")} required>
        {#snippet children()}
        <Select type="single" value={form.values.period_type} onValueChange={(v) => (form.values.period_type = v ?? "year")} disabled={isEdit}>
          <SelectTrigger class="h-9 text-sm w-full">
            {periodTypeLabels[form.values.period_type as keyof typeof periodTypeLabels] || form.values.period_type}
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="year">{m.common_cycle_form_type_year()}</SelectItem>
            <SelectItem value="annual">{m.common_period_type_annual()}</SelectItem>
            <SelectItem value="term">{m.common_period_form_type_term()}</SelectItem>
          </SelectContent>
        </Select>
        {/snippet}
      </FormField>

      {#if form.values.period_type !== "year" && form.values.period_type !== "annual"}
        <FormField id="per_parent" label={m.common_period_form_parent()} error={fieldError("parent_id")}>
          {#snippet children()}
          <Select type="single" value={form.values.parent_id} onValueChange={(v) => (form.values.parent_id = v ?? "")} disabled={isEdit}>
            <SelectTrigger class="h-9 text-sm w-full">
              {selectedParentPeriod
                ? selectedParentPeriod.name_ar ||
                  selectedParentPeriod.name ||
                  m.common_period_form_parent_none()
                : m.common_period_form_parent_none()}
            </SelectTrigger>
            <SelectContent class="[--orbis-overlay-max-height:15rem]">
              <SelectItem value="">{m.common_period_form_parent_none()}</SelectItem>
              {#each periodsList as p}
                <SelectItem value={String(p.id)}>
                  <span class="flex items-center gap-2">
                    {#if p.period_type !== "year"}
                      <ChevronRight size={12} class="text-muted-foreground/50" />
                    {/if}
                    {p.name_ar || p.name}
                  </span>
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
          {/snippet}
        </FormField>
      {:else}
        <FormField id="per_code" label={m.shared_ui_code()} error={fieldError("code")}>
          {#snippet children()}
          <Input
            id="per_code"
            type="text"
            bind:value={form.values.code}
            placeholder={m.shared_ui_example_academic_calendar_code()}
            disabled={form.isSubmitting || isEdit}
          />
          {/snippet}
        </FormField>
      {/if}
    </div>

    {#if form.values.period_type !== "year" && form.values.period_type !== "annual"}
      <div class="mt-4">
        <FormField id="per_scheme" label={m.common_cs_assessment_scheme()}>
          {#snippet children()}
          <AssessmentSchemeSelect
            id="per_scheme"
            {orgId}
            value={form.values.assessment_scheme_id || null}
            onchange={(v) => (form.values.assessment_scheme_id = v ?? "")}
            disabled={form.isSubmitting}
          />
          {/snippet}
        </FormField>
      </div>
    {/if}

        </AccordionContent>
      </AccordionItem>

      <AccordionItem value="schedule" class="rounded-lg">
        <AccordionTrigger class="text-sm font-semibold hover:no-underline">{m.common_year_start_date()} / {m.common_year_end_date()}</AccordionTrigger>
        <AccordionContent>

    <!-- Dates -->
    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
      <FormField id="per_start" label={m.common_year_start_date()} error={fieldError("start_date")} required>
        {#snippet children()}
        <Input
          id="per_start"
          type="date"
          bind:value={form.values.start_date}
          onblur={() => form.markTouched("start_date")}
          required
          disabled={form.isSubmitting}
        />
        {/snippet}
      </FormField>

      <FormField id="per_end" label={m.common_year_end_date()} error={fieldError("end_date")} required>
        {#snippet children()}
        <Input
          id="per_end"
          type="date"
          bind:value={form.values.end_date}
          onblur={() => form.markTouched("end_date")}
          required
          disabled={form.isSubmitting}
        />
        {/snippet}
      </FormField>

      {#if isEdit && form.values.period_type !== "year"}
        <FormField id="per_grade_start" label={m.onboarding_step3_grade_entry_open()}>
          {#snippet children()}
          <Input
            id="per_grade_start"
            type="date"
            bind:value={form.values.grade_entry_starts_at}
            disabled={form.isSubmitting}
          />
          {/snippet}
        </FormField>

        <FormField id="per_grade_end" label={m.onboarding_step3_grade_entry_closed()}>
          {#snippet children()}
          <Input
            id="per_grade_end"
            type="date"
            bind:value={form.values.grade_entry_ends_at}
            disabled={form.isSubmitting}
          />
          {/snippet}
        </FormField>
      {/if}
    </div>

        </AccordionContent>
      </AccordionItem>

    </Accordion>
  </div>

  <!-- Actions -->
  <div class="px-6 py-3 border-t border-border/40 flex gap-2 justify-end shrink-0 bg-background/50">
    <Button
      type="button"
      variant="ghost"
      onclick={onCancel}
      disabled={form.isSubmitting}
    >
      {m.common_action_cancel()}
    </Button>
    <Button
      type="submit"
      variant="lime"
      class="font-semibold px-6"
      disabled={form.isSubmitting}
    >
      {form.isSubmitting ? m.common_period_form_saving() : m.common_action_save()}
    </Button>
  </div>
</form>
