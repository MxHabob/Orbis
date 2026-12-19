<!--
@component SessionCreateSheet
Sheet for creating/editing exam sessions.
Includes choosing the academic period.
-->
<script lang="ts">
import { untrack } from "svelte";
import * as m from "#lib/paraglide/messages";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { FormField } from "@orbis/ui";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import PeriodSelect from "#lib/features/academics/components/period-select.svelte";
import { createPeriodsQuery } from "#lib/features/academics/queries";
import { toast } from "@orbis/ui";
import { api } from "#lib/api";
import { examSessionInputSchema } from "@orbis/schemas";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { authStore, uiStore } from "#lib/stores";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";

type SessionType =
  | "final"
  | "midterm"
  | "quiz"
  | "practical"
  | "re_sit"
  | "supplementary"
  | "oral"
  | "placement"
  | "certification";

type SessionFormValues = {
  name: string;
  name_ar: string;
  session_type: SessionType;
  start_date: string;
  end_date: string;
  period_id: string;
};

type SessionFormPayload = Omit<SessionFormValues, "name"> & { name?: string };

let {
  open = $bindable(false),
  orgId,
  session = null,
  onSuccess,
}: {
  open: boolean;
  orgId: string;
  session?: any;
  onSuccess: (periodId?: string) => void;
} = $props();

const isEdit = $derived(!!session);
const periodsQuery = createPeriodsQuery(() => orgId);
const preferenceScope = () => ({
  userId: authStore.userId,
  organizationId: orgId,
});

function parseSessionType(value: unknown): SessionType {
  const valid = [
    "final",
    "midterm",
    "quiz",
    "practical",
    "re_sit",
    "supplementary",
    "oral",
    "placement",
    "certification",
  ];
  return typeof value === "string" && valid.includes(value)
    ? (value as SessionType)
    : "final";
}

function getInitialValues(currentSession: any): SessionFormValues {
  const defaultType = uiStore.getPreference(
    preferenceScope(),
    "exams.sessionType",
    "final",
    (value): value is SessionType =>
      typeof value === "string" &&
      [
        "final",
        "midterm",
        "quiz",
        "practical",
        "re_sit",
        "supplementary",
        "oral",
        "placement",
        "certification",
      ].includes(value),
  );
  const defaultPeriodId = uiStore.getPreference(
    preferenceScope(),
    "exams.selectedPeriodId",
    "",
    (value): value is string => typeof value === "string",
  );

  return {
    name: String(currentSession?.name ?? ""),
    name_ar: String(currentSession?.name_ar ?? ""),
    session_type: currentSession
      ? parseSessionType(currentSession.session_type)
      : defaultType,
    start_date: currentSession?.start_date
      ? String(currentSession.start_date).slice(0, 10)
      : "",
    end_date: currentSession?.end_date
      ? String(currentSession.end_date).slice(0, 10)
      : "",
    period_id: currentSession?.period_id
      ? String(currentSession.period_id)
      : defaultPeriodId,
  };
}

const form = new FormController<SessionFormValues, SessionFormPayload>({
  initialValues: {
    name: "",
    name_ar: "",
    session_type: "final",
    start_date: "",
    end_date: "",
    period_id: "",
  },
  schema: examSessionInputSchema,
});

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

// Reset form only when sheet opens or target session changes
$effect(() => {
  if (!open) return;
  const currentSession = session;
  untrack(() => {
    form.reset();
    form.values = getInitialValues(currentSession);
  });
});

// Auto-fill period dates when creating a session and dates are still empty
$effect(() => {
  if (!open || isEdit || !form.values.period_id) return;
  const period = (periodsQuery.data ?? []).find(
    (p) => String(p.id) === form.values.period_id,
  );
  if (!period) return;
  untrack(() => {
    if (!form.values.start_date && period.start_date) {
      form.values.start_date = String(period.start_date).slice(0, 10);
    }
    if (!form.values.end_date && period.end_date) {
      form.values.end_date = String(period.end_date).slice(0, 10);
    }
  });
});

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const submitted = await form.submit(async (payload) => {
    let savedPeriodId = payload.period_id;
    if (isEdit && session?.id) {
      await api.updateExamSession(session.id, {
        name: payload.name || payload.name_ar,
        name_ar: payload.name_ar || undefined,
        session_type: payload.session_type,
        start_date: payload.start_date,
        end_date: payload.end_date,
      });
      toast.success(m.operations_ui_exam_session_update_success());
    } else {
      const createdSession = await api.createExamSession({
        name: payload.name || payload.name_ar,
        name_ar: payload.name_ar || undefined,
        session_type: payload.session_type,
        start_date: payload.start_date,
        end_date: payload.end_date,
        period_id: payload.period_id,
      });
      savedPeriodId = createdSession.period_id;
      uiStore.setPreference(
        preferenceScope(),
        "exams.selectedPeriodId",
        String(savedPeriodId),
      );
      uiStore.setPreference(
        preferenceScope(),
        "exams.sessionType",
        payload.session_type,
      );
      toast.success(m.common_exams_create_success());
    }
    open = false;
    onSuccess(isEdit ? undefined : savedPeriodId);
  });

  if (!submitted && form.formError) {
    toast.error(form.formError);
  } else if (!submitted) {
    const validationMessage = Object.values(form.errors).flat()[0];
    toast.error(validationMessage || m.operations_ui_exam_session_invalid());
  }
}
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden"
  >
    <SheetHeader class="text-start select-none border-b border-border/40 pb-4">
      <SheetTitle class="text-lg font-bold text-foreground">
        {isEdit ? m.common_action_edit() : m.common_exams_create_title()}
      </SheetTitle>
    </SheetHeader>

    <form onsubmit={handleSubmit} class="flex-1 flex flex-col overflow-hidden">
      <div class="flex-1 overflow-y-auto py-4 flex flex-col gap-4 px-1">
        <!-- Academic Period Selector -->
        <FormField
          id="session-period"
          label={m.operations_ui_academic_session()}
          error={fieldError("period_id")}
          required
        >
          {#snippet children()}
            <PeriodSelect
              id="session-period"
              bind:value={form.values.period_id}
              placeholder={m.exams_session_select_term()}
              disabled={isEdit || form.isSubmitting}
              class="text-sm"
            />
          {/snippet}
        </FormField>

        <BilingualNameFields
          arId="session-name-ar"
          enId="session-name"
          arLabel={m.common_exams_create_name_ar()}
          enLabel={m.common_exams_create_name()}
          bind:arValue={form.values.name_ar}
          bind:enValue={form.values.name}
          arPlaceholder={m.operations_ui_exam_session_name_example()}
          enPlaceholder="e.g. Final Exams Semester 1"
          arError={fieldError("name_ar")}
          enError={fieldError("name")}
          onArBlur={() => form.markTouched("name_ar")}
          onEnBlur={() => form.markTouched("name")}
          kind="label"
          requestSuggestion={suggestLocalTranslation}
          disabled={form.isSubmitting}
          loadingMessage={m.bilingual_entry_loading()}
          failureMessage={m.bilingual_entry_failure()}
        />

        <!-- Session Type -->
        <FormField
          id="session-type"
          label={m.common_exams_create_type()}
          error={fieldError("session_type")}
          required
        >
          {#snippet children()}
            <Select
              type="single"
              value={form.values.session_type}
              onValueChange={(value: string | undefined) =>
                (form.values.session_type = parseSessionType(value))}
              disabled={form.isSubmitting}
            >
              <SelectTrigger id="session-type" class="h-9 w-full text-sm">
                {form.values.session_type === "final"
                  ? m.exams_session_type_final()
                  : form.values.session_type === "midterm"
                    ? m.exams_session_type_midterm()
                    : form.values.session_type === "quiz"
                      ? m.exams_session_type_quiz()
                      : m.exams_subject_type_practical()}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="final">{m.exams_session_type_final()}</SelectItem>
                <SelectItem value="midterm">{m.exams_session_type_midterm()}</SelectItem>
                <SelectItem value="quiz">{m.exams_session_type_quiz()}</SelectItem>
                <SelectItem value="practical">{m.exams_subject_type_practical()}</SelectItem>
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>

        <!-- Dates Row -->
        <div class="grid grid-cols-2 gap-3">
          <FormField
            id="start-date"
            label={m.common_year_start_date()}
            error={fieldError("start_date")}
            required
          >
            {#snippet children()}
              <Input
                id="start-date"
                type="date"
                bind:value={form.values.start_date}
                disabled={form.isSubmitting}
                class="text-xs h-9"
              />
            {/snippet}
          </FormField>
          <FormField
            id="end-date"
            label={m.common_year_end_date()}
            error={fieldError("end_date")}
            required
          >
            {#snippet children()}
              <Input
                id="end-date"
                type="date"
                bind:value={form.values.end_date}
                disabled={form.isSubmitting}
                class="text-xs h-9"
              />
            {/snippet}
          </FormField>
        </div>
      </div>

      <!-- Footer Actions -->
      <div class="border-t border-border/40 pt-4 flex items-center justify-end gap-2">
        <Button
          type="button"
          variant="ghost"
          class="h-8 px-4 text-xs cursor-pointer"
          onclick={() => (open = false)}
        >
          {m.common_action_cancel()}
        </Button>
        <Button
          type="submit"
          variant="default"
          class="h-8 px-4 text-xs cursor-pointer"
          disabled={form.isSubmitting}
        >
          {#if form.isSubmitting}
            {m.operations_ui_saving()}
          {:else}
            {session ? m.common_action_save() : m.common_exams_create_submit()}
          {/if}
        </Button>
      </div>
    </form>
  </SheetContent>
</Sheet>
