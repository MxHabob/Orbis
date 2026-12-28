<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { Card } from "@orbis/ui/card";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Badge } from "@orbis/ui/badge";
import { Switch } from "@orbis/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Plus, Trash, Eye, Check, Info, Home } from "@orbis/icons";
import { toast } from "@orbis/ui";
import type {
  CommitteeDto,
  CommitteeDistributionPreviewDto,
  CommitteeRuleInput,
  ExamSessionDto,
  SectionDto,
} from "#lib/api";
import {
  createExamCommitteesQuery,
  createCommitteeMutation,
  createDeleteCommitteeMutation,
  createPreviewCommitteeDistributionMutation,
  createDistributeCommitteesMutation,
} from "../queries";

type HallRow = {
  id: string;
  name: string;
  name_ar?: string | null;
  capacity: number;
  is_exam_hall: boolean;
  assigned?: number;
};

let {
  session,
  sections = [],
  roomRows = [],
  canManageRooms = false,
  togglingRoomIds = new Set<string>(),
  onToggleHall = () => {},
  canEdit = true,
}: {
  session: ExamSessionDto;
  sections?: SectionDto[];
  roomRows?: HallRow[];
  canManageRooms?: boolean;
  togglingRoomIds?: Set<string>;
  onToggleHall?: (roomId: string, nextVal: boolean) => void;
  canEdit?: boolean;
} = $props();

const isAr = $derived(getLocale() === "ar");
const committeesQuery = createExamCommitteesQuery(() => session.id);
const createMut = createCommitteeMutation();
const deleteMut = createDeleteCommitteeMutation();
const previewMut = createPreviewCommitteeDistributionMutation();
const distributeMut = createDistributeCommitteesMutation();

let showHalls = $state(false);
let newCode = $state("");
let newName = $state("");
let newLocation = $state("");
let newCapacity = $state(30);
let newType = $state<"independent" | "mixed" | "special_needs">("independent");

let startCommitteeNumber = $state(1);
let rules = $state<
  Array<{
    name: string;
    mode: "independent_per_grade" | "independent_per_section" | "mixed_groups";
    selectedSectionIds: string[];
    max_capacity: number;
    max_groups_per_committee: number;
  }>
>([
  {
    name: m.exams_committees_default_group(),
    mode: "independent_per_grade",
    selectedSectionIds: [],
    max_capacity: 25,
    max_groups_per_committee: 1,
  },
]);

let previewResult = $state<CommitteeDistributionPreviewDto | null>(null);

const committees = $derived<CommitteeDto[]>(committeesQuery.data ?? []);
const totalCommitteeCapacity = $derived(
  committees.length > 0
    ? committees.reduce((sum, c) => sum + (c.capacity || 0), 0)
    : roomRows
        .filter((r) => r.is_exam_hall)
        .reduce((sum, r) => sum + (r.capacity || 0), 0),
);
const activeHalls = $derived(roomRows.filter((r) => r.is_exam_hall));
let allowCapacityOverride = $state(false);

function modeLabel(mode: string): string {
  if (mode === "independent_per_section")
    return m.exams_committees_rule_section();
  if (mode === "mixed_groups") return m.exams_committees_rule_mixed();
  return m.exams_committees_rule_independent();
}

function toggleSection(ruleIdx: number, secId: string) {
  const cur = rules[ruleIdx].selectedSectionIds;
  rules[ruleIdx].selectedSectionIds = cur.includes(secId)
    ? cur.filter((x) => x !== secId)
    : [...cur, secId];
}

function addRule() {
  rules = [
    ...rules,
    {
      name: m.exams_committees_rule_n({ num: rules.length + 1 }),
      mode: "mixed_groups",
      selectedSectionIds: [],
      max_capacity: 36,
      max_groups_per_committee: 2,
    },
  ];
}

function removeRule(idx: number) {
  rules = rules.filter((_, i) => i !== idx);
}

function buildPayload() {
  const parsedRules: CommitteeRuleInput[] = rules.map((r) => ({
    name: r.name.trim() || "Rule",
    mode: r.mode,
    levels: [],
    section_ids: r.selectedSectionIds,
    max_capacity: Number(r.max_capacity) || 30,
    max_groups_per_committee: Number(r.max_groups_per_committee) || 2,
    strategy: "balanced_columns",
  }));
  return {
    exam_session_id: session.id,
    auto_create_committees: committees.length === 0 && activeHalls.length === 0,
    allow_capacity_override: allowCapacityOverride,
    start_committee_number: Number(startCommitteeNumber) || 1,
    rules: parsedRules,
  };
}

async function handleImportFromHalls() {
  if (activeHalls.length === 0) {
    toast.info(m.exams_committees_enable_hall_first());
    return;
  }
  try {
    let created = 0;
    const existingCodes = new Set(committees.map((c) => c.code));
    for (let i = 0; i < activeHalls.length; i++) {
      const hall = activeHalls[i];
      const code = String(i + 1);
      if (existingCodes.has(code)) continue;
      await createMut.mutateAsync({
        exam_session_id: session.id,
        room_id: hall.id,
        code,
        name: hall.name,
        name_ar: hall.name_ar ?? hall.name,
        capacity: hall.capacity || 30,
        committee_type: "independent",
      });
      created += 1;
    }
    toast.success(m.exams_committees_created_from_halls({ count: created }));
  } catch (e: any) {
    toast.error(e?.message ?? "Failed to create committees from halls");
  }
}

async function handleAddCommittee() {
  if (!newCode.trim() || !newName.trim()) {
    toast.error(m.exams_committees_enter_code_name());
    return;
  }
  try {
    await createMut.mutateAsync({
      exam_session_id: session.id,
      code: newCode.trim(),
      name: newName.trim(),
      name_ar: isAr ? newName.trim() : undefined,
      location: newLocation.trim() || undefined,
      capacity: Number(newCapacity) || 30,
      committee_type: newType,
    });
    newCode = "";
    newName = "";
    newLocation = "";
    toast.success(m.exams_committees_added_toast());
  } catch (e: any) {
    toast.error(e?.message ?? "Failed to add committee");
  }
}

async function handlePreview() {
  try {
    previewResult = await previewMut.mutateAsync(buildPayload());
  } catch (e: any) {
    toast.error(e?.message ?? "Preview failed");
  }
}

async function handleDistribute() {
  try {
    previewResult = await distributeMut.mutateAsync(buildPayload());
    toast.success(
      m.exams_committees_distributed_toast({
        assigned: previewResult.assigned_count,
        committees: previewResult.committees.length,
      }),
    );
  } catch (e: any) {
    toast.error(e?.message ?? "Distribution failed");
  }
}
</script>

<div class="space-y-4 p-4">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <h2 class="text-base font-semibold text-foreground">{m.exams_committees_title()}</h2>
    <div class="flex items-center gap-2">
      <Button type="button" variant="outline" size="sm" onclick={() => (showHalls = !showHalls)}>
        <Home size={14} class="me-1" />
        {m.exams_committees_halls_btn({
          active: activeHalls.length,
          total: roomRows.length,
        })}
      </Button>
      <Badge variant="secondary">
        {committees.length || activeHalls.length} {m.exams_committees_count_unit()} ({totalCommitteeCapacity})
      </Badge>
    </div>
  </div>

  {#if showHalls}
    <Card class="p-4 space-y-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h3 class="text-sm font-medium text-foreground">
          {m.exams_committees_physical_halls()}
        </h3>
        {#if canEdit && activeHalls.length > 0}
          <Button type="button" variant="outline" size="sm" onclick={handleImportFromHalls}>
            <Plus size={14} class="me-1" />
            {m.exams_committees_create_from_halls()}
          </Button>
        {/if}
      </div>
      {#if roomRows.length > 0}
        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4">
          {#each roomRows as room (room.id)}
            <div class="flex items-center justify-between rounded-md border border-border/70 bg-background px-3 py-2 text-xs">
              <div>
                <div class="font-medium">{isAr ? room.name_ar || room.name : room.name}</div>
                <div class="text-[11px] text-muted-foreground">
                  {m.exams_committees_capacity_label()} {room.capacity}
                </div>
              </div>
              <Switch
                checked={room.is_exam_hall}
                disabled={!canManageRooms || togglingRoomIds.has(room.id)}
                onCheckedChange={(checked) => onToggleHall(room.id, Boolean(checked))}
              />
            </div>
          {/each}
        </div>
      {/if}
    </Card>
  {/if}

  <Card class="p-4 space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-2">
      <h3 class="text-sm font-medium text-foreground">
        {m.exams_committees_rules_title()}
      </h3>
      <div class="flex items-center gap-2">
        <span class="text-xs text-muted-foreground">{m.exams_committees_start_num_label()}</span>
        <Input
          type="number"
          min={1}
          class="h-8 w-20"
          bind:value={startCommitteeNumber}
        />
        <Button type="button" variant="outline" size="sm" onclick={addRule}>
          <Plus size={14} class="me-1" />
          {m.exams_committees_add_rule()}
        </Button>
      </div>
    </div>

    <div class="space-y-3">
      {#each rules as rule, idx}
        <div class="rounded-md border border-border/70 bg-background p-3 space-y-3">
          <div class="grid grid-cols-1 gap-2 md:grid-cols-12 items-end">
            <div class="md:col-span-4">
              <Input
                class="h-8"
                placeholder={m.exams_committees_group_name_placeholder()}
                bind:value={rule.name}
              />
            </div>
            <div class="md:col-span-4">
              <Select
                type="single"
                value={rule.mode}
                onValueChange={(val) => {
                  if (!val) return;
                  rule.mode = val as typeof rule.mode;
                  if (val === "mixed_groups" && rule.max_groups_per_committee < 2) {
                    rule.max_groups_per_committee = 2;
                  }
                }}
              >
                <SelectTrigger class="h-8 text-xs">
                  {modeLabel(rule.mode)}
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="independent_per_grade">{m.exams_committees_rule_independent()}</SelectItem>
                  <SelectItem value="independent_per_section">{m.exams_committees_rule_section()}</SelectItem>
                  <SelectItem value="mixed_groups">{m.exams_committees_rule_mixed()}</SelectItem>
                </SelectContent>
              </Select>
            </div>
            {#if rule.mode === "mixed_groups"}
              <div class="md:col-span-2">
                <Input
                  type="number"
                  min={1}
                  class="h-8"
                  placeholder={m.exams_committees_capacity_placeholder()}
                  bind:value={rule.max_capacity}
                />
              </div>
              <div class="md:col-span-1">
                <Input
                  type="number"
                  min={2}
                  max={6}
                  class="h-8"
                  bind:value={rule.max_groups_per_committee}
                />
              </div>
            {/if}
            <div class="md:col-span-1 flex justify-end">
              <Button
                type="button"
                variant="ghost"
                size="icon-sm"
                disabled={rules.length <= 1}
                onclick={() => removeRule(idx)}
              >
                <Trash size={14} class="text-destructive" />
              </Button>
            </div>
          </div>

          {#if sections.length > 0}
            <div class="flex flex-wrap gap-1.5 border-t border-border/50 pt-2">
              {#each sections as sec (sec.id)}
                {@const active = rule.selectedSectionIds.includes(sec.id)}
                <Button
                  type="button"
                  size="xs"
                  variant={active ? "default" : "outline"}
                  onclick={() => toggleSection(idx, sec.id)}
                >
                  {isAr ? sec.name_ar || sec.name : sec.name}
                </Button>
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>

    <label class="flex cursor-pointer items-center justify-between gap-3 rounded-md border border-border/60 bg-muted/20 px-3 py-2 text-xs">
      <span class="font-medium text-foreground">{m.exams_committees_allow_overflow()}</span>
      <Switch bind:checked={allowCapacityOverride} disabled={!canEdit} />
    </label>

    <div class="flex flex-wrap items-center gap-2 pt-1">
      <Button
        type="button"
        variant="outline"
        size="sm"
        disabled={previewMut.isPending}
        onclick={handlePreview}
      >
        <Eye size={14} class="me-1" />
        {m.exams_preview()}
      </Button>
      <Button
        type="button"
        size="sm"
        disabled={!canEdit || distributeMut.isPending}
        onclick={handleDistribute}
      >
        <Check size={14} class="me-1" />
        {m.exams_committees_distribute()}
      </Button>
    </div>
  </Card>

  {#if previewResult}
    <Card class="p-4 space-y-3">
      <div class="flex flex-wrap items-center gap-3 text-sm">
        <span>{m.exams_committees_candidates_label()} <strong>{previewResult.total_candidates}</strong></span>
        <span>{m.exams_committees_assigned_label()} <strong>{previewResult.assigned_count}</strong></span>
        {#if previewResult.unassigned_count > 0}
          <span class="text-destructive">
            {m.exams_committees_unassigned_label()} <strong>{previewResult.unassigned_count}</strong>
          </span>
        {/if}
      </div>

      {#each previewResult.warnings as warning}
        <div class="flex items-center gap-2 rounded-md border border-warning/30 bg-warning/10 px-3 py-2 text-xs font-medium text-warning">
          <Info size={14} />
          <span>{warning}</span>
        </div>
      {/each}

      <div class="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
        {#each previewResult.committees as comm}
          <div class="rounded-md border border-border/70 bg-background p-3 text-xs space-y-1.5">
            <div class="flex items-center justify-between font-medium">
              <span>{isAr ? comm.committee_name_ar ?? comm.committee_name : comm.committee_name}</span>
              <Badge variant={comm.committee_type === "mixed" ? "default" : "secondary"}>
                {comm.assigned_count}/{comm.capacity}
              </Badge>
            </div>
            <div class="flex flex-wrap gap-1">
              {#each comm.subgroups as sg}
                <Badge variant="outline" class="text-[11px]">
                  {sg.label}: {sg.count}
                </Badge>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    </Card>
  {/if}

  <Card class="p-4 space-y-3">
    <h3 class="text-sm font-medium text-foreground">
      {m.exams_committees_registered_title()}
    </h3>
    {#if canEdit}
      <div class="grid grid-cols-1 gap-2 sm:grid-cols-5 items-end">
        <Input class="h-8" placeholder={m.exams_committees_code_placeholder()} bind:value={newCode} />
        <Input class="h-8" placeholder={m.exams_committees_name_placeholder()} bind:value={newName} />
        <Input class="h-8" placeholder={m.exams_committees_location_placeholder()} bind:value={newLocation} />
        <Input class="h-8" type="number" min={1} bind:value={newCapacity} />
        <Button type="button" size="sm" onclick={handleAddCommittee} disabled={createMut.isPending}>
          <Plus size={14} class="me-1" />
          {m.exams_committees_add()}
        </Button>
      </div>
    {/if}

    {#if committees.length > 0}
      <div class="divide-y divide-border rounded-md border border-border">
        {#each committees as c}
          <div class="flex items-center justify-between px-3 py-2 text-xs">
            <div class="flex items-center gap-3">
              <Badge variant="outline">{c.code}</Badge>
              <span class="font-medium">{isAr ? c.name_ar ?? c.name : c.name}</span>
              {#if c.location}
                <span class="text-muted-foreground">({c.location})</span>
              {/if}
            </div>
            <div class="flex items-center gap-2">
              <Badge variant="secondary">{c.committee_type}</Badge>
              <span class="text-muted-foreground">{m.exams_committees_capacity_label()} {c.capacity}</span>
              {#if canEdit}
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-sm"
                  onclick={() => deleteMut.mutate({ id: c.id, sessionId: session.id })}
                >
                  <Trash size={14} class="text-destructive" />
                </Button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </Card>
</div>
