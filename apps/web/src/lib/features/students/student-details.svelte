<!--
  @component StudentDetails
  Clean Student Profile & Evaluation Dashboard orchestrator.
  Delegates state/queries to createStudentDetailsState, interactive avatar insights
  to StudentAvatarInsights, and profile editing to StudentProfileForm.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { goto } from "$app/navigation";
import { localizeHref } from "$lib/paraglide/runtime";
import { formatNumber, formatPercent } from "$lib/core/i18n";
import { Button } from "@orbis/ui/button";
import { Card, CardContent } from "@orbis/ui/card";
import { Skeleton } from "@orbis/ui/skeleton";
import AttendanceTrendsCard from "$lib/features/metrics/cards/attendance-trends-card.svelte";
import GradeDistributionCard from "$lib/features/metrics/cards/grade-distribution-card.svelte";
import StudentAvatarInsights from "$lib/features/students/components/student-avatar-insights.svelte";
import StudentProfileForm from "$lib/features/students/components/student-profile-form.svelte";
import AuditTimeline from "$lib/shared/components/audit-timeline.svelte";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import { createStudentDetailsState } from "./student-details-state.svelte";

let { orgId, studentId }: { orgId: string; studentId: string } = $props();

const state = createStudentDetailsState(
  () => orgId,
  () => studentId,
);
</script>

<div class="flex flex-col gap-5 w-full font-sans text-start select-none">
  {#if state.isLoading}
    <div class="flex flex-col gap-5">
      <div class="flex flex-col lg:flex-row items-stretch gap-5">
        <div class="flex items-center gap-4 py-2 lg:w-[330px] xl:w-[370px] shrink-0">
          <Skeleton class="h-28 w-28 rounded-full shrink-0" />
          <Skeleton class="h-12 flex-1 rounded-md" />
        </div>
        <div class="flex-1 grid grid-cols-1 sm:grid-cols-2 2xl:grid-cols-3 gap-4">
          <Skeleton class="h-32 rounded-md" />
          <Skeleton class="h-32 rounded-md" />
          <Skeleton class="h-32 rounded-md sm:col-span-2 2xl:col-span-1" />
        </div>
      </div>
      <div class="grid grid-cols-1 lg:grid-cols-3 gap-4">
        <Skeleton class="h-60 rounded-md lg:col-span-2" />
        <Skeleton class="h-60 rounded-md" />
      </div>
    </div>
  {:else}
    <div class="flex flex-col gap-5 w-full">
      {#if state.student?.status === "inactive"}
        <div
          role="status"
          class="flex flex-wrap items-center justify-between gap-3 rounded-md border border-amber-500/30 bg-amber-500/5 px-4 py-3"
        >
          <p class="text-sm text-amber-800 dark:text-amber-200">
            {m.student_registration_draft_saved()}
          </p>
          <Button
            variant="outline"
            size="sm"
            onclick={() =>
              goto(localizeHref(`/${orgId}/students/${studentId}/edit`))}
          >
            {m.student_registration_resume_draft()}
          </Button>
        </div>
      {/if}

      <!-- Evaluation Dashboard Section -->
      <div class="flex flex-col gap-5">
        {#if state.evaluationLoading}
          <div class="flex flex-col gap-5">
            <div class="flex flex-col lg:flex-row items-stretch gap-5">
              <div class="flex items-center gap-4 py-2 lg:w-[330px] xl:w-[370px] shrink-0">
                <Skeleton class="h-28 w-28 rounded-full shrink-0" />
                <Skeleton class="h-12 flex-1 rounded-md" />
              </div>
              <div class="flex-1 grid grid-cols-1 sm:grid-cols-2 2xl:grid-cols-3 gap-4">
                <Skeleton class="h-32 rounded-md" />
                <Skeleton class="h-32 rounded-md" />
                <Skeleton class="h-32 rounded-md sm:col-span-2 2xl:col-span-1" />
              </div>
            </div>
          </div>
        {:else}
          <div class="flex flex-col gap-5">
            <!-- Top Row: Large Containerless Avatar + Animated Status Beside Responsive KPI Cards -->
            <div class="flex flex-col lg:flex-row items-stretch gap-5">
              <StudentAvatarInsights insights={state.studentInsights} />

              <!-- 3 Clean KPI Cards Beside Avatar (2 cols on laptop, 3 cols on 2xl) -->
              <div class="flex-1 grid grid-cols-1 sm:grid-cols-2 2xl:grid-cols-3 gap-4">
                <a href={localizeHref(`/${orgId}/students/${studentId}/grades`)} class="block h-full group">
                  <Card class="flex flex-col justify-between h-full transition-colors group-hover:border-primary/40">
                    <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
                      <div class="flex items-baseline justify-between gap-2">
                        <span class="text-sm font-medium text-muted-foreground">{m.academics_card_average_grade()}</span>
                        <span class="text-sm font-mono text-muted-foreground">
                          {#if state.academicStats.hasData && state.academicStats.gradeLetter !== "—"}
                            {state.academicStats.gradeLetter}
                          {:else if state.academicStats.gpa}
                            {state.academicStats.gpa}
                          {/if}
                        </span>
                      </div>
                      <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none tabular-nums">
                        {state.academicStats.hasData ? formatPercent(state.academicStats.avg) : "—"}
                      </div>
                      <div class="h-2 w-full overflow-hidden rounded-full bg-muted">
                        <div
                          class="h-full rounded-full bg-primary transition-all"
                          style="width: {state.academicStats.hasData ? Math.max(4, Math.min(100, Math.round(state.academicStats.avg))) : 0}%"
                        ></div>
                      </div>
                    </CardContent>
                  </Card>
                </a>

                <a href={localizeHref(`/${orgId}/students/${studentId}/attendance`)} class="block h-full group">
                  <Card class="flex flex-col justify-between h-full transition-colors group-hover:border-primary/40">
                    <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
                      <div class="flex items-baseline justify-between gap-2">
                        <span class="text-sm font-medium text-muted-foreground">{m.common_card_attendance_rate()}</span>
                        <span class="text-sm font-mono text-muted-foreground">
                          {formatNumber(state.attendanceStats.present)} {m.academics_attendance_day_unit()}
                        </span>
                      </div>
                      <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none tabular-nums">
                        {state.attendanceStats.hasData ? formatPercent(state.attendanceStats.rate) : "—"}
                      </div>
                      <div class="h-2 w-full overflow-hidden rounded-full bg-muted">
                        <div
                          class="h-full rounded-full transition-all {state.attendanceStats.hasData && state.attendanceStats.rate < 85 ? 'bg-amber-500' : 'bg-emerald-500'}"
                          style="width: {state.attendanceStats.hasData ? Math.max(4, Math.min(100, Math.round(state.attendanceStats.rate))) : 0}%"
                        ></div>
                      </div>
                    </CardContent>
                  </Card>
                </a>

                <a href={localizeHref(`/${orgId}/students/${studentId}/behavior`)} class="block h-full group sm:col-span-2 2xl:col-span-1">
                  <Card class="flex flex-col justify-between h-full transition-colors group-hover:border-primary/40">
                    <CardContent class="p-5 flex flex-col justify-between gap-4 h-full">
                      <div class="flex items-baseline justify-between gap-2">
                        <span class="text-sm font-medium text-muted-foreground">{m.ui_copy_behavioral_standing_968ef046()}</span>
                        <span class="text-sm font-mono text-muted-foreground">
                          +{formatNumber(state.behaviorStats.positive)} / -{formatNumber(state.behaviorStats.negative)}
                        </span>
                      </div>
                      <div class="text-3xl sm:text-4xl font-bold font-mono text-foreground leading-none tabular-nums">
                        {formatNumber(state.behaviorStats.points)}<span class="text-sm font-normal text-muted-foreground ms-1.5">{m.academics_behavior_points()}</span>
                      </div>
                      <div class="h-2 w-full overflow-hidden rounded-full bg-muted">
                        <div
                          class="h-full rounded-full transition-all {state.behaviorStats.negative >= 2 ? 'bg-amber-500' : 'bg-primary'}"
                          style="width: {Math.max(4, Math.min(100, Math.round(state.behaviorStats.points)))}%"
                        ></div>
                      </div>
                    </CardContent>
                  </Card>
                </a>
              </div>
            </div>

            {#if state.sectionId}
              <div class="grid grid-cols-1 lg:grid-cols-3 gap-4">
                <div class="lg:col-span-2">
                  <AttendanceTrendsCard {orgId} selectedClass={state.sectionId} />
                </div>
                <div>
                  <GradeDistributionCard {orgId} selectedClass={state.sectionId} />
                </div>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <StudentProfileForm details={state} />

      <div class="mt-2">
        {#key state.auditTimelineVersion}
          <AuditTimeline entityType="student" entityId={studentId} />
        {/key}
      </div>
    </div>
  {/if}
</div>

<SettingsBottomBar
  visible={state.isDirty}
  isDirty={state.isDirty}
  isSaving={state.isSaving}
  onsave={() => state.saveStudentDetails()}
  onreset={state.resetStudentDetails}
/>
