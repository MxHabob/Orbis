<script lang="ts">
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { OrbisGrid, type OrbisColumnDef } from "@orbis/svelte-grid";
import { Search } from "@orbis/icons";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { ministryApi } from "#lib/api/ministry";
import type { GradeRow } from "#lib/types";

let query = $state("");
let results = $state<GradeRow[]>([]);

const columns: OrbisColumnDef[] = [
  {
    id: "school_name_ar",
    prop: "school_name_ar",
    header: m.ministry_col_school(),
    name: "School",
    width: 200,
    readonly: true,
  },
  {
    id: "student_number",
    prop: "student_number",
    header: m.ministry_col_student_no(),
    name: "Student No",
    width: 130,
    readonly: true,
    cellClass: "font-mono",
  },
  {
    id: "seat_number",
    prop: "seat_number",
    header: m.ministry_col_seat_no(),
    name: "Seat No",
    width: 110,
    readonly: true,
    cellClass: "font-mono",
  },
  {
    id: "student_name_ar",
    prop: "student_name_ar",
    header: m.ministry_col_student(),
    name: "Student",
    width: 220,
    readonly: true,
    cellClass: "font-medium",
  },
  {
    id: "section_name",
    prop: "section_name",
    header: m.ministry_col_section(),
    name: "Section",
    width: 130,
    readonly: true,
  },
  {
    id: "subject_name",
    prop: "subject_name",
    header: m.ministry_col_subject(),
    name: "Subject",
    width: 150,
    readonly: true,
  },
  {
    id: "score",
    prop: "score",
    header: m.ministry_col_score(),
    name: "Score",
    width: 100,
    type: "number",
    align: "center",
    readonly: true,
  },
];

async function handleSubmit(event: SubmitEvent) {
  event.preventDefault();
  try {
    results = await ministryApi.searchGrades(query);
  } catch (err) {
    toast.error(String(err));
  }
}
</script>

<div class="flex h-full w-full flex-col gap-4 overflow-hidden p-4 sm:p-6">
  <h1 class="shrink-0 text-xl font-semibold text-foreground">
    {m.ministry_search_title()}
  </h1>

  <form onsubmit={handleSubmit} class="flex shrink-0 gap-2">
    <div class="relative flex-1">
      <Search class="pointer-events-none absolute top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground ltr:left-3 rtl:right-3" />
      <Input
        bind:value={query}
        placeholder={m.ministry_search_placeholder()}
        class="h-9 text-xs ltr:pl-9 rtl:pr-9"
      />
    </div>
    <Button type="submit" variant="default" size="sm">
      <Search size={13} />
      {m.ministry_search_btn()}
    </Button>
  </form>

  <div class="min-h-0 flex-1 w-full overflow-hidden">
    {#if results.length === 0}
      <div class="flex h-full items-center justify-center rounded-md border border-dashed border-border/60 p-8 text-xs text-muted-foreground">
        {m.ministry_no_search_results()}
      </div>
    {:else}
      <OrbisGrid
        source={results}
        {columns}
        toolbar={false}
        rtl={getLocale() === "ar"}
        readonly
      />
    {/if}
  </div>
</div>
