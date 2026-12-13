<script lang="ts">
import {
  BookOpen,
  Keyframes,
  Pin,
  Search,
  User,
  Users,
  XMark,
} from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import type { OrgUnitDto } from "$lib/api";
import PeriodSelect from "$lib/features/academics/components/period-select.svelte";
import SectionSelect from "$lib/features/academics/components/section-select.svelte";
import SubjectSelect from "$lib/features/academics/components/subject-select.svelte";
import TeacherSelect from "$lib/features/academics/components/teacher-select.svelte";
import { getOrgUnitLocationPath } from "$lib/features/academics/room-location";

type ViewMode = "class" | "teacher" | "room" | "subject" | "matrix";

interface Props {
  activePeriodId: string;
  periods: any[];
  viewMode: ViewMode;
  selectedSectionId: string;
  selectedTeacherId: string;
  selectedRoomId: string;
  selectedSubjectId: string;
  searchTerm?: string;
  compactView?: boolean;
  classes: any[];
  teachers: any[];
  rooms: any[];
  orgUnits: OrgUnitDto[];
  subjects: any[];
  onPeriodChange?: (periodId: string) => void;
}

let {
  activePeriodId = $bindable(""),
  periods = [],
  viewMode = $bindable("class"),
  selectedSectionId = $bindable(""),
  selectedTeacherId = $bindable(""),
  selectedRoomId = $bindable(""),
  selectedSubjectId = $bindable(""),
  searchTerm = $bindable(""),
  compactView = $bindable(false),
  classes = [],
  teachers = [],
  rooms = [],
  orgUnits = [],
  subjects = [],
  onPeriodChange,
}: Props = $props();

const orgUnitsById = $derived(
  new Map(orgUnits.map((unit) => [String(unit.id), unit])),
);

const selectedRoom = $derived(
  rooms.find((r) => String(r.id) === selectedRoomId),
);

function handlePeriodSelect(val: string | null) {
  if (!val) return;
  activePeriodId = val;
  onPeriodChange?.(val);
}

const viewModes: { id: ViewMode; label: () => string; icon: any }[] = [
  { id: "class", label: m.academics_studio_classes, icon: Users },
  { id: "teacher", label: m.academics_studio_teachers, icon: User },
  { id: "room", label: m.academics_studio_rooms, icon: Pin },
  { id: "subject", label: m.academics_studio_subject, icon: BookOpen },
  { id: "matrix", label: m.academics_planning_studio_title, icon: Keyframes },
];
</script>

<header
  class="@container w-full shrink-0 border-b border-border/50 px-3 py-2 sm:px-6 select-none"
>
  <div class="flex flex-col gap-2 @3xl:flex-row @3xl:items-center @3xl:justify-between">
    <!-- Start: View Perspectives + Contextual Entity Picker -->
    <div class="flex min-w-0 flex-wrap items-center gap-2 @3xl:flex-nowrap">
      <div
        role="tablist"
        aria-label={m.academics_planning_studio_title()}
        class="flex max-w-full flex-1 items-center gap-0.5 overflow-x-auto scrollbar-hide rounded-md border border-border bg-muted/30 p-0.5 @3xl:flex-initial"
      >
        {#each viewModes as mode (mode.id)}
          {@const Icon = mode.icon}
          {@const isActive = viewMode === mode.id}
          <button
            type="button"
            role="tab"
            aria-selected={isActive}
            class="flex shrink-0 cursor-pointer items-center gap-1.5 rounded-sm px-2.5 py-1 text-xs whitespace-nowrap transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring {isActive
              ? 'bg-card font-semibold text-foreground shadow-2xs'
              : 'font-medium text-muted-foreground hover:text-foreground'}"
            onclick={() => (viewMode = mode.id)}
          >
            <Icon
              size={13}
              class={isActive ? "text-primary" : "text-muted-foreground/80"}
            />
            <span>{mode.label()}</span>
          </button>
        {/each}
      </div>

      {#if viewMode === "class"}
        <div class="w-44 @sm:w-52">
          <SectionSelect
            items={classes}
            size="sm"
            value={selectedSectionId || null}
            placeholder={m.academics_studio_select_class()}
            class="border-border bg-card font-medium"
            onchange={(val) => (selectedSectionId = val ?? "")}
          />
        </div>
      {:else if viewMode === "teacher"}
        <div class="w-44 @sm:w-52">
          <TeacherSelect
            items={teachers}
            size="sm"
            value={selectedTeacherId || null}
            placeholder={m.academics_studio_select_teacher()}
            class="border-border bg-card font-medium"
            onchange={(val) => (selectedTeacherId = val ?? "")}
          />
        </div>
      {:else if viewMode === "room"}
        <Select
          type="single"
          value={selectedRoomId}
          onValueChange={(val) => (selectedRoomId = val ?? "")}
        >
          <SelectTrigger
            class="h-8 w-44 border-border bg-card text-xs font-medium @sm:w-52"
          >
            <div class="flex items-center gap-1.5 truncate">
              <Pin size={13} class="shrink-0 text-muted-foreground" />
              <span class="truncate">
                {selectedRoom
                  ? l(selectedRoom.name_ar, selectedRoom.name)
                  : m.academics_studio_select_room()}
              </span>
            </div>
          </SelectTrigger>
          <SelectContent class="[--orbis-overlay-max-height:15rem] text-start">
            {#each rooms as r (r.id)}
              <SelectItem value={String(r.id)} class="text-xs">
                {l(r.name_ar, r.name)}
                {#if r.org_unit_id}
                  ({getOrgUnitLocationPath(String(r.org_unit_id), orgUnitsById) || "—"})
                {/if}
              </SelectItem>
            {/each}
          </SelectContent>
        </Select>
      {:else if viewMode === "subject"}
        <div class="w-44 @sm:w-52">
          <SubjectSelect
            items={subjects}
            size="sm"
            value={selectedSubjectId || null}
            placeholder={m.academics_schedule_select_subject()}
            class="border-border bg-card font-medium"
            onchange={(val) => (selectedSubjectId = val ?? "")}
          />
        </div>
      {/if}
    </div>

    <!-- End: Quick Search & Period -->
    <div class="grid w-full grid-cols-1 gap-2 @sm:grid-cols-[1fr_11rem] @3xl:flex @3xl:w-auto @3xl:items-center @3xl:gap-1.5">
      <div class="relative min-w-0 @3xl:w-48">
        <Search
          size={13}
          class="pointer-events-none absolute inset-s-2.5 top-1/2 -translate-y-1/2 text-muted-foreground"
        />
        <Input
          bind:value={searchTerm}
          placeholder={m.academics_schedule_quick_filter()}
          class="h-8 border-border bg-card ps-9 pe-7 text-xs"
        />
        {#if searchTerm}
          <button
            type="button"
            class="absolute inset-e-1.5 top-1/2 -translate-y-1/2 rounded-sm p-0.5 text-muted-foreground hover:text-foreground"
            onclick={() => (searchTerm = "")}
            aria-label="Clear"
          >
            <XMark size={12} />
          </button>
        {/if}
      </div>

      <div class="w-full @sm:w-44">
        <PeriodSelect
          items={periods}
          size="sm"
          value={activePeriodId || null}
          placeholder={m.academics_studio_select_period()}
          class="border-border bg-card font-medium"
          onchange={handlePeriodSelect}
        />
      </div>
    </div>
  </div>
</header>
