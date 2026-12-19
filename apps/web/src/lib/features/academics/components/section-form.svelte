<script lang="ts">
import * as m from "#lib/paraglide/messages";
import {
  api,
  type CreateSectionRequest,
  type UpdateSectionRequest,
  type SectionDto,
} from "#lib/api";
import { createOrgUnitsQuery } from "#lib/features/settings/queries";
import AssessmentSchemeSelect from "#lib/features/academics/components/assessment-scheme-select.svelte";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { FormField } from "@orbis/ui";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import InputColor from "#lib/shared/components/input-color.svelte";
import { toast } from "@orbis/ui";
import { classFormInputSchema, type ClassFormInput } from "@orbis/schemas";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";
import { untrack } from "svelte";

interface ClassFormValues {
  unit_id: string;
  name: string;
  name_ar: string;
  code: string;
  grade_level: string;
  track: string;
  capacity: number;
  color: string;
  assessment_scheme_id: string;
}

let {
  orgId,
  section,
  showHeader = true,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  section?: SectionDto | null;
  showHeader?: boolean;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const unitsQuery = createOrgUnitsQuery(() => orgId);
const units = $derived(unitsQuery.data ?? []);

// Form state
const form = new FormController<ClassFormValues, ClassFormInput>({
  initialValues: untrack(() => ({
    unit_id: section?.unit_id ? String(section.unit_id) : "",
    name: section?.name ?? "",
    name_ar: section?.name_ar ?? "",
    code: section?.code ?? "",
    grade_level: section?.level ?? "",
    track: section?.track ?? section?.division ?? "",
    capacity: section?.capacity ?? 30,
    color: section?.color ?? "",
    assessment_scheme_id: section?.assessment_scheme_id ?? "",
  })),
  schema: classFormInputSchema,
});

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const submitted = await form.submit(async (values) => {
    const unitId = values.unit_id || (units[0]?.id ? String(units[0].id) : "");
    if (!unitId) {
      throw new Error(m.shared_ui_organizational_unit_required());
    }

    const request = {
      unit_id: unitId,
      name: values.name || values.name_ar || "",
      name_ar: values.name_ar || undefined,
      code: values.code || undefined,
      capacity: values.capacity,
      color: values.color || undefined,
      level: values.grade_level || "1",
      track: values.track || undefined,
      assessment_scheme_id: section
        ? form.values.assessment_scheme_id || null
        : form.values.assessment_scheme_id || undefined,
    } as const;
    if (section) {
      await api.updateSection(section.id, request as UpdateSectionRequest);
      toast.success(m.common_account_save_success());
    } else {
      await api.createSection(request as CreateSectionRequest);
      toast.success(m.academics_class_toast_success());
    }
  });
  if (submitted) {
    form.reset();
    onSuccess();
  } else if (form.formError) {
    toast.error(form.formError);
  } else if (Object.keys(form.errors).length > 0) {
    toast.error(m.academics_class_toast_error_name());
  }
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden gap-0">
	{#if showHeader}
		<SheetHeader class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0">
			<SheetTitle class="text-xl font-bold text-foreground">
				{section ? m.common_action_edit() : m.academics_class_sheet_title()}
			</SheetTitle>
		</SheetHeader>
	{/if}

	<div class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide text-start">
		<BilingualNameFields
			arId="name_ar"
			enId="name_en"
			arLabel={m.academics_class_label_name_ar()}
			enLabel={m.academics_class_label_name_en()}
			bind:arValue={form.values.name_ar}
			bind:enValue={form.values.name}
			arPlaceholder={m.academics_class_placeholder_name_ar()}
			enPlaceholder={m.common_class_placeholder_name_en()}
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
		>
			{#snippet arControl({ id, placeholder, required, disabled, ariaInvalid, ariaDescribedBy, onInput, onBlur })}
				<InputColor
					{id}
					{placeholder}
					bind:value={form.values.name_ar}
					bind:color={form.values.color}
					onvalueinput={onInput}
					onblur={onBlur}
					{required}
					{disabled}
					ariaInvalid={ariaInvalid}
					ariaDescribedBy={ariaDescribedBy}
				/>
			{/snippet}
		</BilingualNameFields>

		<!-- Organizational Unit -->
		<div class="grid grid-cols-1 gap-4">
			{#if units.length > 0}
				<FormField id="unit_select" label={m.common_word_unit()} error={fieldError("unit_id")}>
					{#snippet children()}
					<Select
						type="single"
						value={form.values.unit_id || (units[0]?.id ? String(units[0].id) : "")}
						onValueChange={(v) => (form.values.unit_id = v ?? "")}
					>
						<SelectTrigger class="h-9 text-xs w-full">
							{units.find(u => String(u.id) === (form.values.unit_id || String(units[0]?.id)))?.name_ar || units.find(u => String(u.id) === (form.values.unit_id || String(units[0]?.id)))?.name || m.common_word_unit()}
						</SelectTrigger>
						<SelectContent class="[--orbis-overlay-max-height:13rem]">
							{#each units as u (u.id)}
								<SelectItem value={String(u.id)}>
									{u.name_ar || u.name}
								</SelectItem>
							{/each}
						</SelectContent>
					</Select>
					{/snippet}
				</FormField>
			{/if}

		</div>

		<!-- Two Columns Row -->
		<div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
			<!-- Class Code -->
			<FormField id="code" label={m.academics_class_label_code()} error={fieldError("code")}>
				{#snippet children()}
				<Input 
					id="code"
					type="text" 
					bind:value={form.values.code}
					onblur={() => form.markTouched("code")}
					placeholder={m.academics_class_placeholder_code()}
				/>
				{/snippet}
			</FormField>

			<!-- Grade Level -->
			<FormField id="grade" label={m.common_class_label_grade()} error={fieldError("grade_level")}>
				{#snippet children()}
				<Input 
					id="grade"
					type="text" 
					bind:value={form.values.grade_level}
					onblur={() => form.markTouched("grade_level")}
					placeholder={m.academics_class_placeholder_grade()}
				/>
				{/snippet}
			</FormField>
		</div>

		<FormField id="track" label={m.settings_general_educational_track()} error={fieldError("track")}>
			{#snippet children()}
			<Input
				id="track"
				type="text"
				bind:value={form.values.track}
				onblur={() => form.markTouched("track")}
			/>
			{/snippet}
		</FormField>

		<!-- Capacity -->
		<FormField id="capacity" label={m.academics_class_label_capacity()} error={fieldError("capacity")} required>
			{#snippet children()}
			<Input 
				id="capacity"
				type="number" 
				bind:value={form.values.capacity}
				onblur={() => form.markTouched("capacity")}
				min="1"
				step="1"
			/>
			{/snippet}
		</FormField>

		<!-- Section-level Assessment Scheme (e.g. Grade 9 / specialized class) -->
		<FormField id="section_scheme" label={m.common_cs_assessment_scheme()}>
			{#snippet children()}
			<AssessmentSchemeSelect
				id="section_scheme"
				{orgId}
				value={form.values.assessment_scheme_id || null}
				onchange={(v) => (form.values.assessment_scheme_id = v ?? "")}
				disabled={form.isSubmitting}
			/>
			{/snippet}
		</FormField>
	</div>

	<!-- Form Actions -->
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
			class="font-semibold"
			disabled={form.isSubmitting}
		>
			{form.isSubmitting ? m.common_state_saving() : m.settings_action_save_changes()}
		</Button>
	</div>
</form>
