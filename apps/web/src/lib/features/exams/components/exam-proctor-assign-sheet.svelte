<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { createMutation, createQuery } from "@tanstack/svelte-query";
import { FormField } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Switch } from "@orbis/ui/switch";
import {
  Sheet,
  SheetContent,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@orbis/ui/sheet";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { toast } from "@orbis/ui";
import { z } from "zod";

import { api, extractErrorMessage } from "$lib/api";
import TeacherSelect from "$lib/features/academics/components/teacher-select.svelte";
import { createAllEmployeesQuery } from "$lib/features/employees/queries";
import { formatDate } from "$lib/core/i18n";
import { getLocale } from "$lib/paraglide/runtime";
import { FormController } from "$lib/shared/forms/form-controller.svelte";

let {
  open = $bindable(false),
  orgId,
  schedules,
  onSuccess,
}: {
  open: boolean;
  orgId: string;
  schedules: Array<{
    id: string;
    exam_date: string;
    start_time: string;
    end_time: string;
  }>;
  onSuccess: () => void;
} = $props();

const assignmentSchema = z.object({
  exam_schedule_id: z
    .string()
    .trim()
    .min(1, m.operations_ui_proctor_select_schedule()),
  room_id: z.string().trim().min(1, m.operations_ui_proctor_select_room()),
  teacher_id: z
    .string()
    .trim()
    .min(1, m.operations_ui_proctor_select_teacher()),
  is_chief: z.boolean(),
});

const form = new FormController({
  initialValues: {
    exam_schedule_id: "",
    room_id: "",
    teacher_id: "",
    is_chief: false,
  },
  schema: assignmentSchema,
});

const roomsQuery = createQuery(() => ({
  queryKey: ["exam-proctor-rooms", orgId],
  queryFn: () => api.listRooms(),
  enabled: open && !!orgId,
  staleTime: 5 * 60 * 1000,
}));

const employeesQuery = createAllEmployeesQuery(
  () => orgId,
  () => ({ status: "active" }),
  () => open && !!orgId,
);

const assignMutation = createMutation(() => ({
  mutationFn: (payload: z.infer<typeof assignmentSchema>) =>
    api.assignProctor(payload),
}));

const rooms = $derived(roomsQuery.data ?? []);
const examHalls = $derived(rooms.filter((room) => room.is_exam_hall));
const employees = $derived(employeesQuery.data?.items ?? []);
const selectedSchedule = $derived(
  schedules.find((schedule) => schedule.id === form.values.exam_schedule_id),
);
const isLoadingOptions = $derived(
  roomsQuery.isLoading || employeesQuery.isLoading,
);
const isSaving = $derived(form.isSubmitting || assignMutation.isPending);

async function handleSubmit() {
  const submitted = await form.submit(async (payload) => {
    await assignMutation.mutateAsync(payload);
    toast.success(m.operations_ui_proctor_assign_success());
    form.reset();
    open = false;
    onSuccess();
  });

  if (!submitted && form.formError) {
    console.error("Failed to assign exam proctor:", form.formError);
  }
}
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-md"
    class="flex h-full flex-col overflow-hidden p-0 text-start select-none"
  >
    <SheetHeader class="shrink-0 border-b border-border px-5 py-4">
      <SheetTitle class="text-sm font-semibold text-foreground">
        {m.operations_ui_assign_proctors()}
      </SheetTitle>
    </SheetHeader>

    <form
      class="flex flex-1 flex-col overflow-hidden"
      onsubmit={(event) => { event.preventDefault(); handleSubmit(); }}
    >
      <div class="flex flex-1 flex-col gap-4 overflow-y-auto p-5">
        {#if schedules.length === 0}
          <p class="text-xs text-muted-foreground">{m.academics_exams_no_exams_scheduled()}</p>
        {:else}
          <FormField
            id="proctor-schedule"
            label={m.operations_ui_proctor_select_schedule()}
            error={form.errors.exam_schedule_id?.[0]}
            required
          >
            <Select
              type="single"
              value={form.values.exam_schedule_id}
              onValueChange={(value) => form.setField("exam_schedule_id", value ?? "")}
              disabled={isLoadingOptions || isSaving}
            >
              <SelectTrigger id="proctor-schedule" class="h-9 w-full text-xs">
                {selectedSchedule
                  ? `${formatDate(selectedSchedule.exam_date, "date") || selectedSchedule.exam_date} · ${selectedSchedule.start_time}–${selectedSchedule.end_time}`
                  : m.operations_ui_proctor_select_schedule()}
              </SelectTrigger>
              <SelectContent>
                {#each schedules as schedule (schedule.id)}
                  <SelectItem value={schedule.id}>
                    {formatDate(schedule.exam_date, "date") || schedule.exam_date}
                    · {schedule.start_time}–{schedule.end_time}
                  </SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </FormField>

          <FormField
            id="proctor-room"
            label={m.operations_ui_proctor_select_room()}
            error={form.errors.room_id?.[0]}
            required
          >
            <Select
              type="single"
              value={form.values.room_id}
              onValueChange={(value) => form.setField("room_id", value ?? "")}
              disabled={isLoadingOptions || isSaving || examHalls.length === 0}
            >
              <SelectTrigger id="proctor-room" class="h-9 w-full text-xs">
                {examHalls.find((room) => room.id === form.values.room_id)?.name_ar
                  || examHalls.find((room) => room.id === form.values.room_id)?.name
                  || m.operations_ui_proctor_select_room()}
              </SelectTrigger>
              <SelectContent>
                {#each examHalls as room (room.id)}
                  <SelectItem value={room.id}>{room.name_ar || room.name}</SelectItem>
                {/each}
              </SelectContent>
            </Select>
          </FormField>

          <FormField
            id="proctor-teacher"
            label={getLocale() === "ar" ? "المراقب / الموظف" : "Proctor / employee"}
            error={form.errors.teacher_id?.[0]}
            required
          >
            <TeacherSelect
              {orgId}
              id="proctor-teacher"
              items={employees}
              value={form.values.teacher_id || null}
              placeholder={getLocale() === "ar" ? "اختر مراقبًا من الموظفين النشطين" : "Choose an active employee"}
              required
              disabled={isLoadingOptions || isSaving || employees.length === 0}
              class="h-9 text-xs"
              onchange={(value) => form.setField("teacher_id", value ?? "")}
            />
          </FormField>

          <label class="flex cursor-pointer items-center justify-between gap-4 rounded-md border border-border px-3 py-3 text-xs">
            <span class="text-foreground">{m.operations_ui_proctor_chief()}</span>
            <Switch
              checked={form.values.is_chief}
              onCheckedChange={(checked) => form.setField("is_chief", checked)}
              disabled={isSaving}
            />
          </label>
        {/if}

        {#if roomsQuery.error || employeesQuery.error}
          <p class="text-xs text-destructive" role="alert">
            {extractErrorMessage(roomsQuery.error || employeesQuery.error)}
          </p>
        {:else if !isLoadingOptions && schedules.length > 0 && examHalls.length === 0}
          <p class="text-xs text-muted-foreground">{m.operations_ui_proctor_no_exam_halls()}</p>
        {:else if !isLoadingOptions && schedules.length > 0 && employees.length === 0}
          <p class="text-xs text-muted-foreground">{getLocale() === "ar" ? "لا يوجد موظفون نشطون متاحون للتكليف." : "No active employees are available for assignment."}</p>
        {/if}

        {#if form.formError}
          <p class="text-xs text-destructive" role="alert">{form.formError}</p>
        {/if}
      </div>

      <SheetFooter class="shrink-0 flex-row items-center justify-end gap-2 border-t border-border px-5 py-3.5">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onclick={() => { form.reset(); open = false; }}
        >
          {m.common_action_cancel()}
        </Button>
        <Button
          type="submit"
          variant="default"
          size="sm"
          disabled={isSaving || isLoadingOptions || schedules.length === 0 || examHalls.length === 0 || employees.length === 0}
        >
          {isSaving ? m.operations_ui_proctor_assigning() : m.operations_ui_assign_proctors()}
        </Button>
      </SheetFooter>
    </form>
  </SheetContent>
</Sheet>
