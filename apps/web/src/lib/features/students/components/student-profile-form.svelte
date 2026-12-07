<!--
  @component StudentProfileForm
  Clean form strictly for `students` & `enrollment` fields.
  Personal fields (`persons` table) open via the universal PersonDetailsSheet.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import SectionSelect from "$lib/features/academics/components/section-select.svelte";
import {
  Card,
  CardAction,
  CardContent,
  CardHeader,
  CardTitle,
} from "@orbis/ui/card";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Switch } from "@orbis/ui/switch";
import { User } from "@orbis/icons";
import { useQueryClient } from "@tanstack/svelte-query";
import { queryKeys } from "$lib/api";
import PersonDetailsSheet from "$lib/shared/components/person-details-sheet.svelte";
import StudyModeSelect from "$lib/shared/components/study-mode-select.svelte";
import { formatStudyMode } from "../study-mode";
import type { StudentDetailsState } from "../student-details-state.svelte";

let { details }: { details: StudentDetailsState } = $props();

const queryClient = useQueryClient();
let personSheetOpen = $state(false);
</script>

<form onsubmit={details.saveStudentDetails} class="flex flex-col gap-6">
  <Card class="w-full rounded-md border-border/80 shadow-none">
    <CardHeader class="py-3 px-6 border-b border-border/50 flex flex-row items-center justify-between gap-2">
      <CardTitle class="text-[11px] font-bold text-muted-foreground uppercase tracking-wider text-start select-none">
        {m.common_form_student_info()}
      </CardTitle>
      {#if details.person?.id}
        <CardAction>
          <Button
            type="button"
            variant="outline"
            size="xs"
            class="h-7 gap-1.5 text-xs"
            onclick={() => (personSheetOpen = true)}
          >
            <User size={13} />
            <span>{m.common_action_edit()}</span>
          </Button>
        </CardAction>
      {/if}
    </CardHeader>

    <CardContent class="p-0 divide-y divide-border/70">
      <!-- Status -->
      <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between gap-4">
        <div class="flex flex-col gap-1 text-start">
          <span class="text-xs font-bold text-foreground">{m.students_student_detail_row_status_title()}</span>
          <span class="text-[10px] text-muted-foreground">{m.students_student_detail_row_status_desc()}</span>
        </div>
        <div class="w-full md:w-80 shrink-0 flex items-center gap-2">
          <Switch
            id="student_status_switch"
            checked={details.isActiveState}
            onCheckedChange={(checked) => (details.isActiveState = checked)}
            disabled={details.student?.status === "inactive"}
          />
          <Label for="student_status_switch" class="text-xs text-muted-foreground select-none cursor-pointer">
            {details.isActiveState ? m.common_phase_active() : m.students_student_detail_row_status_inactive()}
          </Label>
        </div>
      </div>

      <!-- Class/Section -->
      <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between gap-4">
        <div class="flex flex-col gap-1 text-start">
          <span class="text-xs font-bold text-foreground">{m.common_form_target_class()} *</span>
          <span class="text-[10px] text-muted-foreground">{m.students_student_detail_row_class_desc()}</span>
        </div>
        <div class="w-full md:w-80 shrink-0">
          <SectionSelect
            orgId={details.orgId}
            value={details.sectionId || null}
            onchange={(v) => (details.sectionId = v ?? "")}
            class="w-full"
          />
        </div>
      </div>

      <!-- Study Mode -->
      <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between gap-4">
        <div class="flex flex-col gap-1 text-start">
          <span class="text-xs font-bold text-foreground">{m.bulk_entry_localized_study_mode()}</span>
          <span class="text-[10px] text-muted-foreground">{m.ui_copy_study_mode_enrollment_track_2468575d()}</span>
        </div>
        <div class="w-full md:w-80 shrink-0">
          {#if details.activeEnrollment}
            <StudyModeSelect
              value={details.currentStudyMode}
              disabled={details.isUpdatingStudyMode}
              onchange={(value) => {
                if (value) void details.handleStudyModeChange(value);
              }}
            />
          {:else}
            <Input
              type="text"
              class="text-xs h-9 bg-muted/30"
              value={formatStudyMode(details.currentStudyMode)}
              disabled
            />
          {/if}
        </div>
      </div>

      <!-- Academic ID -->
      <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between gap-4">
        <div class="flex flex-col gap-1 text-start">
          <span class="text-xs font-bold text-foreground">{m.common_form_student_number()}</span>
          <span class="text-[10px] text-muted-foreground">{m.students_student_detail_row_student_number_desc()}</span>
        </div>
        <div class="w-full md:w-80 shrink-0">
          <Input type="text" class="text-xs h-9 bg-muted/30 font-mono" value={details.studentNumber} disabled />
        </div>
      </div>
    </CardContent>
  </Card>
</form>

<PersonDetailsSheet
  bind:open={personSheetOpen}
  personId={details.person?.id}
  onSuccess={() =>
    queryClient.invalidateQueries({ queryKey: queryKeys.student.detail(details.studentId) })
  }
/>
