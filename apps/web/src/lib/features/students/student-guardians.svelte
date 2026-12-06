<!--
  @component StudentGuardians
  Guardians linked to a student, with contact details and management sheet.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { confirmStore } from "$lib/stores";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import {
  Card,
  CardHeader,
  CardTitle,
  CardAction,
  CardContent,
} from "@orbis/ui/card";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { Badge } from "@orbis/ui/badge";
import { Pencil, Plus, Trash, User, Users } from "@orbis/icons";
import PersonDetailsSheet from "$lib/shared/components/person-details-sheet.svelte";
import SplitActionMenu from "$lib/shared/components/split-action-menu.svelte";
import StudentSectionState from "$lib/features/students/components/student-section-state.svelte";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type GuardianDto,
  type UserDto,
} from "$lib/api";
import GuardianLinkSheet from "$lib/features/students/components/guardian-link-sheet.svelte";

let { orgId, studentId }: { orgId: string; studentId: string } = $props();
const queryClient = useQueryClient();

const relations: Record<string, string> = {
  father: m.common_guardians_relationship_father(),
  mother: m.common_guardians_relationship_mother(),
  sibling: m.common_guardians_relation_sibling(),
  grandparent: m.common_guardians_relation_grandparent(),
  uncle: m.common_guardians_relation_uncle(),
  other: m.common_guardians_relationship_other(),
};

const guardiansQuery = createQuery(() => ({
  queryKey: queryKeys.student.guardians(studentId),
  queryFn: async () => {
    const links = await api.listGuardians(studentId);
    const userMap: Record<string, UserDto> = {};
    await Promise.all(
      links.map(async (link) => {
        try {
          const u = await api.getUser(link.guardian_id);
          if (u) {
            userMap[link.guardian_id] = u;
            return;
          }
        } catch {
          // Fallback to person lookup when guardian_id is a person_id
        }
        try {
          const p = await api.getPerson(link.guardian_id);
          if (p) {
            userMap[link.guardian_id] = {
              id: p.id,
              person_id: p.id,
              full_name: p.full_name_ar || p.full_name,
              full_name_ar: p.full_name_ar ?? undefined,
              phone: p.phone ?? undefined,
              email: p.email ?? "",
              national_id: p.national_id ?? undefined,
            } as UserDto;
          }
        } catch {}
      }),
    );
    return { links, userMap };
  },
  enabled: !!studentId,
  staleTime: 3 * 60 * 1000,
}));

const guardians = $derived(guardiansQuery.data?.links ?? []);
const guardianUsers = $derived(guardiansQuery.data?.userMap ?? {});
const isLoading = $derived(guardiansQuery.isLoading);
let sheetOpen = $state(false);
let editTarget = $state<GuardianDto | null>(null);
let personSheetOpen = $state(false);
let selectedPersonId = $state<string | null>(null);

function getGuardianUser(link: GuardianDto): UserDto | null {
  return guardianUsers[link.guardian_id] ?? null;
}

function getRelationLabel(r: string | undefined | null): string {
  return relations[String(r ?? "")] ?? String(r ?? "—");
}

function openCreate() {
  editTarget = null;
  sheetOpen = true;
}

function openEdit(link: GuardianDto) {
  editTarget = link;
  sheetOpen = true;
}

async function handleDelete(link: GuardianDto) {
  const confirmed = await confirmStore.prompt({
    title: m.operations_ui_delete_question_title(),
    description: m.common_guardians_delete_confirm(),
    confirmText: m.common_action_delete(),
    variant: "destructive",
  });
  if (!confirmed) return;
  try {
    await api.removeGuardian(studentId, link.guardian_id);
    toast.success(m.common_guardians_delete_success());
    await queryClient.invalidateQueries({
      queryKey: queryKeys.student.guardians(studentId),
    });
  } catch (e: unknown) {
    toast.error(
      `${m.common_guardians_delete_failed()}: ${extractErrorMessage(e)}`,
    );
  }
}
</script>

<div class="flex flex-col gap-4">
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div>
      <h2 class="text-sm font-bold text-foreground">{m.common_guardians_tab()}</h2>
      <p class="text-[11px] text-muted-foreground">{m.common_guardians_desc()}</p>
    </div>
    <Button onclick={openCreate} size="sm" class="h-8 gap-1.5 text-xs">
      <Plus size={13} />
      {m.common_guardians_add()}
    </Button>
  </div>

  {#if isLoading}
    <div class="flex flex-col gap-3">
      {#each Array(3) as _, i (i)}
        <Skeleton class="h-20 w-full rounded-md" />
      {/each}
    </div>
  {:else if guardians.length === 0}
    <StudentSectionState
      icon={Users}
      title={m.common_guardians_empty()}
      description={m.common_guardians_empty_desc()}
    >
      {#snippet action()}
        <Button onclick={openCreate} size="sm" class="gap-1.5 text-xs">
          <Plus size={13} />
          {m.common_guardians_add()}
        </Button>
      {/snippet}
    </StudentSectionState>
  {:else}
    <div class="grid grid-cols-1 gap-4">
      {#each guardians as link, index (link.id)}
        {@const user = getGuardianUser(link)}
        <Card class="w-full">
          <CardHeader class="py-3 px-6 flex flex-row items-center justify-between">
            <CardTitle class="text-[11px] font-bold text-muted-foreground uppercase tracking-wider text-start select-none">
              {m.common_form_guardian_number()} {index + 1}
            </CardTitle>
            <CardAction>
              <SplitActionMenu
                label={m.common_action_edit_simple()}
                menuLabel={m.operations_ui_actions()}
                icon={Pencil}
                actions={[
                  ...(user?.person_id
                    ? [
                        {
                          id: "person-details",
                          label: m.common_form_student_info(),
                          icon: User,
                          onSelect: () => {
                            selectedPersonId = user.person_id;
                            personSheetOpen = true;
                          },
                        },
                      ]
                    : []),
                  {
                    id: "unlink",
                    label: m.common_action_unlink(),
                    icon: Trash,
                    destructive: true,
                    onSelect: () => handleDelete(link),
                  },
                ]}
                onprimary={() => openEdit(link)}
              />
            </CardAction>
          </CardHeader>

          <CardContent class="p-0">
            <div class="flex flex-col divide-y divide-border">
              <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between border-b border-border gap-4">
                <div class="flex flex-col gap-1 text-start">
                  <span class="text-xs font-semibold text-foreground">{m.common_word_fullname()}</span>
                  <span class="text-[11px] text-muted-foreground leading-relaxed">{m.common_form_guardian_fullname_desc()}</span>
                </div>
                <div class="w-full md:w-120 shrink-0 text-start font-medium text-sm text-foreground">
                  {user?.full_name ?? user?.full_name_ar ?? "—"}
                </div>
              </div>

              <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between border-b border-border gap-4">
                <div class="flex flex-col gap-1 text-start">
                  <span class="text-xs font-semibold text-foreground">{m.common_word_phone()}</span>
                  <span class="text-[11px] text-muted-foreground leading-relaxed">{m.common_form_guardian_phone_desc()}</span>
                </div>
                <div class="w-full md:w-120 shrink-0 text-start font-mono text-sm text-foreground">
                  {user?.phone ?? "—"}
                </div>
              </div>

              {#if user?.email && !user.email.endsWith("@orbis.local")}
                <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between border-b border-border gap-4">
                  <div class="flex flex-col gap-1 text-start">
                    <span class="text-xs font-semibold text-foreground">{m.common_word_email()}</span>
                    <span class="text-[11px] text-muted-foreground leading-relaxed">{m.common_guardians_email_desc()}</span>
                  </div>
                  <div class="w-full md:w-120 shrink-0 text-start font-mono text-sm text-foreground">
                    {user.email}
                  </div>
                </div>
              {/if}

              <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between border-b border-border gap-4">
                <div class="flex flex-col gap-1 text-start">
                  <span class="text-xs font-semibold text-foreground">{m.common_bulk_col_guardian_rel()}</span>
                  <span class="text-[11px] text-muted-foreground leading-relaxed">{m.common_form_guardian_rel_desc()}</span>
                </div>
                <div class="w-full md:w-120 shrink-0 text-start font-medium text-sm text-foreground">
                  {getRelationLabel(link.relationship)}
                </div>
              </div>

              <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between border-b border-border gap-4">
                <div class="flex flex-col gap-1 text-start">
                  <span class="text-xs font-semibold text-foreground">{m.common_form_guardian_national_id_label()}</span>
                  <span class="text-[11px] text-muted-foreground leading-relaxed">{m.common_form_guardian_nid_desc()}</span>
                </div>
                <div class="w-full md:w-120 shrink-0 text-start font-mono text-sm text-foreground">
                  {user?.national_id ?? "—"}
                </div>
              </div>

              <div class="px-6 py-4 flex flex-col md:flex-row md:items-center justify-between last:border-b-0 gap-4">
                <div class="flex flex-col gap-1 text-start">
                  <span class="text-xs font-semibold text-foreground">{m.common_guardians_roles_title()}</span>
                  <span class="text-[11px] text-muted-foreground leading-relaxed">{m.common_guardians_roles_desc()}</span>
                </div>
                <div class="w-full md:w-120 shrink-0 flex flex-col gap-3">
                  <div class="flex flex-wrap gap-2 justify-start">
                    {#if link.is_primary}
                      <Badge variant="brand" class="text-[10px]">{m.common_form_guardian_role_primary()}</Badge>
                    {/if}
                    {#if link.is_emergency_contact}
                      <Badge variant="outline" class="text-[10px]">{m.common_form_guardian_role_emergency()}</Badge>
                    {/if}
                    {#if link.is_authorized_pickup}
                      <Badge variant="outline" class="text-[10px]">{m.operations_ui_authorized_for_pickup()}</Badge>
                    {/if}
                    {#if link.is_payer}
                      <Badge variant="secondary" class="text-[10px]">{m.common_form_guardian_role_payer()}</Badge>
                    {/if}
                  </div>
                </div>
              </div>
            </div>
          </CardContent>
        </Card>
      {/each}
    </div>
  {/if}
</div>

<GuardianLinkSheet
  bind:open={sheetOpen}
  {orgId}
  {studentId}
  editData={editTarget}
  onSuccess={() => queryClient.invalidateQueries({ queryKey: queryKeys.student.guardians(studentId) })}
/>

<PersonDetailsSheet
  bind:open={personSheetOpen}
  personId={selectedPersonId}
  onSuccess={() => queryClient.invalidateQueries({ queryKey: queryKeys.student.guardians(studentId) })}
/>
