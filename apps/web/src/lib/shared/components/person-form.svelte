<!--
  @component PersonForm
  Standalone form for viewing and editing any `persons` record.
  Follows the canonical FormController + @orbis/schemas + TanStack Query/Mutation pattern.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { untrack } from "svelte";
import { personFormInputSchema, type PersonFormInput } from "@orbis/schemas";
import { FormField, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Skeleton } from "@orbis/ui/skeleton";
import * as Sheet from "@orbis/ui/sheet";
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from "@orbis/ui/accordion";
import BloodTypeSelect from "$lib/shared/components/blood-type-select.svelte";
import GenderSelect from "$lib/shared/components/gender-select.svelte";
import MaritalStatusSelect from "$lib/shared/components/marital-status-select.svelte";
import NationalitySelect from "$lib/shared/components/nationality-select.svelte";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import { splitPersonName } from "$lib/shared/utils/person-name";
import { FormController } from "$lib/shared/forms/form-controller.svelte";
import {
  createPersonQuery,
  createUpdatePersonMutation,
} from "$lib/features/students/queries";
import { getLocale } from "$lib/paraglide/runtime";
import {
  extractErrorMessage,
  type PersonDto,
  type UpdatePersonInput,
} from "$lib/api";

let {
  personId,
  readonly = false,
  onSuccess,
  onCancel,
}: {
  personId: string;
  readonly?: boolean;
  onSuccess?: (person: PersonDto) => void;
  onCancel?: () => void;
} = $props();

import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
const isArabic = $derived(getLocale() === "ar");

const personQuery = createPersonQuery(() => personId);
const updatePersonMutation = createUpdatePersonMutation();
const person = $derived(personQuery.data);

const form: FormController<PersonFormInput> = untrack(
  () =>
    new FormController<PersonFormInput>({
      initialValues: {
        nameAr: "",
        nameEn: "",
        displayName: "",
        gender: "male",
        birthDate: "",
        nationalId: "",
        passportNumber: "",
        nationality: "",
        placeOfBirth: "",
        bloodType: "",
        maritalStatus: "",
        phone: "",
        email: "",
        address: "",
        medicalNotes: "",
        specialNeedsNotes: "",
      },
      schema: personFormInputSchema,
    }),
);

let hydratedKey = $state("");
$effect(() => {
  if (!person) return;
  const nextKey = `${person.id}:${person.updated_at}`;
  if (hydratedKey === nextKey) return;

  const arName =
    [person.first_name_ar, person.middle_name_ar, person.last_name_ar]
      .filter((p) => p?.trim())
      .join(" ") ||
    person.full_name_ar ||
    person.display_name ||
    person.full_name ||
    "";
  const enRaw = [person.first_name, person.middle_name, person.last_name]
    .filter((p) => p?.trim())
    .join(" ");
  const enName =
    /[\u0600-\u06FF]/.test(enRaw) && !/[A-Za-z]/.test(enRaw) ? "" : enRaw;

  const nextValues: PersonFormInput = {
    nameAr: arName,
    nameEn: enName,
    displayName: person.display_name || "",
    gender: person.gender || "male",
    birthDate: person.birth_date ? String(person.birth_date).slice(0, 10) : "",
    nationalId: person.national_id || "",
    passportNumber: person.passport_number || "",
    nationality: person.nationality || "",
    placeOfBirth: person.place_of_birth || "",
    bloodType: person.blood_type || "",
    maritalStatus: person.marital_status || "",
    phone: person.phone || "",
    email: person.email || "",
    address: person.address || "",
    medicalNotes: person.medical_notes || "",
    specialNeedsNotes: person.special_needs_notes || "",
  };
  form.reset();
  for (const [key, value] of Object.entries(nextValues) as Array<
    [keyof PersonFormInput, string]
  >) {
    form.setField(key, value);
  }
  hydratedKey = nextKey;
});

const headerTitle = $derived.by(() => {
  if (!person) return m.employees_tab_personal();
  return isArabic
    ? person.full_name_ar || person.display_name || person.full_name
    : person.full_name || person.display_name || person.full_name_ar || "";
});

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

function buildUpdatePayload(values: PersonFormInput): UpdatePersonInput {
  const ar = splitPersonName(values.nameAr, "");
  const en = splitPersonName(values.nameEn || values.nameAr, ar.firstName);
  return {
    first_name_ar: ar.firstName || null,
    middle_name_ar: ar.middleName || null,
    last_name_ar: values.nameAr.trim().includes(" ") ? ar.lastName : null,
    first_name: en.firstName || null,
    middle_name: en.middleName || null,
    last_name: (values.nameEn || values.nameAr).trim().includes(" ")
      ? en.lastName
      : null,
    display_name: values.displayName.trim() || values.nameAr.trim() || null,
    gender: values.gender || null,
    birth_date: values.birthDate || null,
    national_id: values.nationalId.trim() || null,
    passport_number: values.passportNumber.trim() || null,
    nationality: values.nationality.trim() || null,
    place_of_birth: values.placeOfBirth.trim() || null,
    blood_type: values.bloodType.trim() || null,
    marital_status: values.maritalStatus.trim() || null,
    phone: values.phone.trim() || null,
    email: values.email.trim() || null,
    address: values.address.trim() || null,
    medical_notes: values.medicalNotes.trim() || null,
    special_needs_notes: values.specialNeedsNotes.trim() || null,
  };
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  if (readonly) return;

  let savedPerson: PersonDto | null = null;
  const success = await form.submit(async (values: PersonFormInput) => {
    savedPerson = await updatePersonMutation.mutateAsync({
      id: personId,
      data: buildUpdatePayload(values),
    });
  });

  if (success && savedPerson) {
    toast.success(m.common_form_success_update());
    onSuccess?.(savedPerson);
  } else if (form.formError) {
    toast.error(form.formError);
  }
}
</script>

<form
  class="flex flex-col h-full overflow-hidden gap-0 font-sans text-start"
  onsubmit={handleSubmit}
>
  <Sheet.Header class="px-6 py-4 border-b border-border/40 shrink-0 text-start">
    <Sheet.Title class="text-base font-bold text-foreground truncate">
      {headerTitle}
    </Sheet.Title>
    <Sheet.Description class="text-[11px] font-mono text-muted-foreground truncate">
      {personId}
    </Sheet.Description>
  </Sheet.Header>

  {#if personQuery.isLoading}
    <div class="flex-1 overflow-y-auto p-6 flex flex-col gap-4">
      <Skeleton class="h-24 w-full rounded-md" />
      <Skeleton class="h-32 w-full rounded-md" />
      <Skeleton class="h-28 w-full rounded-md" />
    </div>
  {:else if personQuery.error}
    <div class="flex-1 flex flex-col items-center justify-center gap-3 p-6 text-center">
      <p class="text-xs font-semibold text-destructive">{m.common_load_error()}</p>
      <p class="text-[11px] text-muted-foreground">{extractErrorMessage(personQuery.error)}</p>
      <Button type="button" variant="outline" size="sm" onclick={() => personQuery.refetch()}>
        {m.common_retry()}
      </Button>
    </div>
  {:else}
    <div class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide">
      <Accordion type="multiple" value={["identity", "personal", "contact"]} class="flex flex-col gap-4">
        <!-- Names & Auto-Translation -->
        <AccordionItem value="identity" class="rounded-md border border-border/60 px-4">
          <AccordionTrigger class="text-sm font-semibold hover:no-underline py-3">
            {m.common_form_full_name_ar()} / {m.common_form_full_name_en()}
          </AccordionTrigger>
          <AccordionContent class="pt-2 pb-4 space-y-4">
            <BilingualNameFields
              arId="person-name-ar"
              enId="person-name-en"
              arLabel={m.common_form_full_name_ar()}
              enLabel={m.common_form_full_name_en()}
              bind:arValue={form.values.nameAr}
              bind:enValue={form.values.nameEn}
              arError={fieldError("nameAr")}
              enError={fieldError("nameEn")}
              kind="person-name"
              requestSuggestion={suggestLocalTranslation}
              arRequired
              disabled={readonly || form.isSubmitting}
              loadingMessage={m.bilingual_entry_loading()}
              failureMessage={m.bilingual_entry_failure()}
            />

            <FormField label={m.common_word_fullname()} error={fieldError("displayName")}>
              <Input
                class="h-9 text-sm"
                value={form.values.displayName}
                oninput={(e) => form.setField("displayName", e.currentTarget.value)}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>
          </AccordionContent>
        </AccordionItem>

        <!-- Personal & Official Documents -->
        <AccordionItem value="personal" class="rounded-md border border-border/60 px-4">
          <AccordionTrigger class="text-sm font-semibold hover:no-underline py-3">
            {m.common_form_doc_national_id()} & {m.common_form_nationality()}
          </AccordionTrigger>
          <AccordionContent class="pt-2 pb-4 grid grid-cols-1 sm:grid-cols-2 gap-4">
            <FormField label={m.common_form_sex()} error={fieldError("gender")}>
              <GenderSelect
                value={form.values.gender}
                onchange={(v) => form.setField("gender", v ?? "male")}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.common_bulk_col_dob()} error={fieldError("birthDate")}>
              <Input
                type="date"
                class="h-9 text-sm font-mono"
                value={form.values.birthDate}
                oninput={(e) => form.setField("birthDate", e.currentTarget.value)}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.common_form_doc_national_id()} error={fieldError("nationalId")}>
              <Input
                class="h-9 text-sm font-mono"
                value={form.values.nationalId}
                oninput={(e) => form.setField("nationalId", e.currentTarget.value)}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.ui_copy_passport_33cc7232()} error={fieldError("passportNumber")}>
              <Input
                class="h-9 text-sm font-mono"
                value={form.values.passportNumber}
                oninput={(e) => form.setField("passportNumber", e.currentTarget.value)}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.common_form_nationality()} error={fieldError("nationality")}>
              <NationalitySelect
                value={form.values.nationality}
                onchange={(v: string | null) => form.setField("nationality", v ?? "")}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.common_form_place_of_birth()} error={fieldError("placeOfBirth")}>
              <Input
                class="h-9 text-sm"
                value={form.values.placeOfBirth}
                oninput={(e) => form.setField("placeOfBirth", e.currentTarget.value)}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.employees_blood_type()} error={fieldError("bloodType")}>
              <BloodTypeSelect
                value={form.values.bloodType || null}
                onchange={(v) => form.setField("bloodType", v ?? "")}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.employees_marital_status()} error={fieldError("maritalStatus")}>
              <MaritalStatusSelect
                value={form.values.maritalStatus || null}
                onchange={(v) => form.setField("maritalStatus", v ?? "")}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>
          </AccordionContent>
        </AccordionItem>

        <!-- Contact & Medical -->
        <AccordionItem value="contact" class="rounded-md border border-border/60 px-4">
          <AccordionTrigger class="text-sm font-semibold hover:no-underline py-3">
            {m.common_word_phone()} & {m.ui_copy_medical_special_needs_c30793bd()}
          </AccordionTrigger>
          <AccordionContent class="pt-2 pb-4 space-y-4">
            <div class="grid grid-cols-1 sm:grid-cols-2 gap-4">
              <FormField label={m.common_word_phone()} error={fieldError("phone")}>
                <Input
                  type="tel"
                  class="h-9 text-sm font-mono"
                  value={form.values.phone}
                  oninput={(e) => form.setField("phone", e.currentTarget.value)}
                  disabled={readonly || form.isSubmitting}
                />
              </FormField>

              <FormField label={m.common_word_email()} error={fieldError("email")}>
                <Input
                  type="email"
                  class="h-9 text-sm font-mono"
                  value={form.values.email}
                  oninput={(e) => form.setField("email", e.currentTarget.value)}
                  disabled={readonly || form.isSubmitting}
                />
              </FormField>
            </div>

            <FormField label={m.common_form_address()} error={fieldError("address")}>
              <Input
                class="h-9 text-sm"
                value={form.values.address}
                oninput={(e) => form.setField("address", e.currentTarget.value)}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.ui_copy_medical_notes_allergies_7ed23c0e()} error={fieldError("medicalNotes")}>
              <Input
                class="h-9 text-sm"
                value={form.values.medicalNotes}
                oninput={(e) => form.setField("medicalNotes", e.currentTarget.value)}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>

            <FormField label={m.ui_copy_special_needs_accommodations_95953f5b()} error={fieldError("specialNeedsNotes")}>
              <Input
                class="h-9 text-sm"
                value={form.values.specialNeedsNotes}
                oninput={(e) => form.setField("specialNeedsNotes", e.currentTarget.value)}
                disabled={readonly || form.isSubmitting}
              />
            </FormField>
          </AccordionContent>
        </AccordionItem>
      </Accordion>
    </div>

    <div class="px-6 py-3 border-t border-border/40 flex gap-2 shrink-0 bg-background/50">
      <Button
        type="button"
        variant="ghost"
        class="flex-1 h-9 text-sm"
        onclick={onCancel}
      >
        {m.common_action_cancel()}
      </Button>
      {#if !readonly}
        <Button
          type="submit"
          class="flex-1 h-9 text-sm font-semibold"
          disabled={form.isSubmitting || updatePersonMutation.isPending}
        >
          {form.isSubmitting || updatePersonMutation.isPending ? m.common_state_saving() : m.common_action_save()}
        </Button>
      {/if}
    </div>
  {/if}
</form>
