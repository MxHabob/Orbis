<script lang="ts">
import { page } from "$app/state";
import * as m from "$lib/paraglide/messages";
import { getLocale } from "$lib/paraglide/runtime";
import { formatNumber } from "$lib/core/i18n";
import { Plus, Trash } from "@orbis/icons";
import {
  OrbisGrid,
  type ActionItem,
  type DataQuery,
  type GridActionEvent,
  type OrbisColumnDef,
} from "@orbis/svelte-grid";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Dialog, DialogContent } from "@orbis/ui/dialog";
import { createSubjectsQuery } from "$lib/features/academics/queries";
import QtiImportForm from "$lib/features/learning/components/qti-import-form.svelte";
import QuestionBankCreateSheet from "$lib/features/learning/components/question-bank-create-sheet.svelte";
import {
  createLearningMutations,
  createLearningQuestionBanksQuery,
  createLearningQuestionsQuery,
  localizedTitle,
} from "$lib/features/learning/queries";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import { confirmStore } from "$lib/stores";

const orgId = $derived(page.params.orgId || "");
const banksQuery = createLearningQuestionBanksQuery();
const subjectsQuery = createSubjectsQuery(() => orgId);
const { deleteQuestionBank } = createLearningMutations();

const banks = $derived(banksQuery.data ?? []);
const subjects = $derived(subjectsQuery.data ?? []);

let searchQuery = $state("");
let selectedIds = $state<Set<string>>(new Set());
let isBulkProcessing = $state(false);
let bankSheetOpen = $state(false);
let qtiDialogOpen = $state(false);
let activeBankId = $state("");
let questionsDialogOpen = $state(false);

const questionsQuery = createLearningQuestionsQuery(() =>
  questionsDialogOpen ? activeBankId : "",
);
const questions = $derived(questionsQuery.data ?? []);

const filteredBanks = $derived.by(() => {
  const q = searchQuery.trim().toLowerCase();
  if (!q) return banks;
  return banks.filter(
    (b) =>
      b.title.toLowerCase().includes(q) ||
      (b.title_ar ?? "").toLowerCase().includes(q),
  );
});

const gridSource = $derived(
  filteredBanks.map((bank, i) => ({
    ...bank,
    __idx: i + 1,
    __selected: selectedIds.has(bank.id),
    title_display: localizedTitle(bank.title, bank.title_ar),
    short_id: bank.id.slice(0, 8),
  })),
);

const bankActions: ActionItem[] = [
  {
    id: "view_questions",
    label: m.learning_banks_title(),
    icon: "ClipboardCheck",
  },
  {
    id: "import_qti",
    label: m.learning_import_qti_title(),
    icon: "Plus",
  },
  {
    id: "delete",
    label: m.common_action_delete(),
    icon: "Trash",
    variant: "destructive",
  },
];

const columns = $derived.by<OrbisColumnDef[]>(() => [
  {
    id: "__selected",
    prop: "__selected",
    header: "",
    name: "",
    width: 44,
    size: 44,
    type: "boolean",
    align: "center",
    sort: false,
    pin: "left",
  },
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    readonly: true,
    align: "center",
    pin: "left",
  },
  {
    id: "title_display",
    prop: "title_display",
    header: m.learning_banks_title(),
    name: "Bank",
    width: 300,
    size: 300,
    readonly: true,
    pin: "left",
    cellClass: "font-medium",
  },
  {
    id: "short_id",
    prop: "short_id",
    header: "ID",
    name: "ID",
    width: 120,
    size: 120,
    readonly: true,
    cellClass: "font-mono text-xs text-muted-foreground",
  },
  {
    id: "actions",
    prop: "actions",
    header: m.ui_copy_actions_c48127a5(),
    name: "Actions",
    width: 120,
    size: 120,
    type: "action",
    align: "center",
    readonly: true,
    meta: { items: bankActions },
  },
]);

const questionColumns: OrbisColumnDef[] = [
  {
    id: "__idx",
    prop: "__idx",
    header: "#",
    name: "#",
    width: 48,
    size: 48,
    align: "center",
    readonly: true,
  },
  {
    id: "question_type",
    prop: "question_type",
    header: "Type",
    name: "Type",
    width: 160,
    size: 160,
    type: "badge",
    readonly: true,
  },
  {
    id: "default_points",
    prop: "default_points",
    header: "Points",
    name: "Points",
    width: 100,
    size: 100,
    align: "center",
    readonly: true,
    cellClass: "font-mono",
  },
];

const questionRows = $derived(
  questions.map((q, i) => ({
    ...q,
    __idx: i + 1,
  })),
);

function toggleSelect(id: string, selected?: boolean) {
  const next = new Set(selectedIds);
  const shouldSelect = selected ?? !next.has(id);
  if (shouldSelect) next.add(id);
  else next.delete(id);
  selectedIds = next;
}

function clearSelection() {
  selectedIds = new Set();
}

async function handleDeleteBank(bankId: string, title: string) {
  const confirmed = await confirmStore.prompt({
    title: m.common_action_delete(),
    description: title,
    confirmText: m.common_action_delete(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
  });
  if (!confirmed) return;
  try {
    await deleteQuestionBank.mutateAsync(bankId);
    const next = new Set(selectedIds);
    next.delete(bankId);
    selectedIds = next;
    toast.success(m.common_action_save());
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  }
}

async function handleBulkDelete() {
  const ids = Array.from(selectedIds);
  if (ids.length === 0) return;
  const confirmed = await confirmStore.prompt({
    title: m.common_action_delete(),
    description: `${formatNumber(ids.length)} ${m.learning_banks_title()}`,
    confirmText: m.common_action_delete(),
    cancelText: m.common_action_cancel(),
    variant: "destructive",
  });
  if (!confirmed) return;
  isBulkProcessing = true;
  try {
    for (const bankId of ids) {
      await deleteQuestionBank.mutateAsync(bankId);
    }
    toast.success(m.common_action_save());
    clearSelection();
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isBulkProcessing = false;
  }
}

function handleGridAction(event: GridActionEvent) {
  const row = event.row as { id?: string; title_display?: string } | undefined;
  if (!row?.id) return;

  if (event.actionId === "toggle-select" || event.actionId === "select") {
    toggleSelect(row.id, event.selected);
  } else if (event.actionId === "select-all") {
    const next = new Set(selectedIds);
    for (const id of event.selectedIds ?? []) {
      if (event.selected) next.add(id);
      else next.delete(id);
    }
    selectedIds = next;
  } else if (event.actionId === "import_qti") {
    activeBankId = row.id;
    qtiDialogOpen = true;
  } else if (
    event.actionId === "view_questions" ||
    event.actionId === "dblclick"
  ) {
    activeBankId = row.id;
    questionsDialogOpen = true;
  } else if (event.actionId === "delete") {
    void handleDeleteBank(row.id, row.title_display ?? "");
  }
}
</script>

<svelte:head>
  <title>{m.learning_banks_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="relative flex h-full flex-col overflow-hidden bg-background">
  <div class="min-h-0 flex-1 px-4 pb-4 pt-4">
    <OrbisGrid
      {columns}
      source={gridSource}
      selectedRowIds={selectedIds}
      loading={banksQuery.isLoading}
      height="100%"
      rtl={getLocale() === "ar"}
      clientQuery
      search={searchQuery}
      onquerychange={(query: DataQuery) => (searchQuery = query.search ?? "")}
      readonly
      onaction={handleGridAction}
      emptyTitle={m.learning_banks_title()}
    >
      {#snippet emptyActions()}
        <Button size="sm" onclick={() => (bankSheetOpen = true)}>
          <Plus size={15} />
          {m.learning_create_bank()}
        </Button>
      {/snippet}

      {#snippet toolbarActions()}
        <Button size="sm" onclick={() => (bankSheetOpen = true)}>
          <Plus size={15} />
          {m.learning_create_bank()}
        </Button>
      {/snippet}
    </OrbisGrid>
  </div>

  <SettingsBottomBar
    visible={selectedIds.size > 0}
    isDirty={selectedIds.size > 0}
    isSaving={isBulkProcessing}
    showReset={false}
    statusVariant="primary"
    message={`${formatNumber(selectedIds.size)} ${m.learning_banks_title()}`}
  >
    {#snippet actions()}
      <Button
        type="button"
        variant="ghost"
        size="sm"
        class="h-7 px-2 text-xs font-medium text-muted-foreground hover:text-foreground"
        onclick={clearSelection}
      >
        {m.common_action_cancel()}
      </Button>
      <Button
        type="button"
        variant="destructive"
        size="sm"
        class="h-7 gap-1.5 px-2.5 text-xs"
        disabled={isBulkProcessing}
        onclick={() => void handleBulkDelete()}
      >
        <Trash size={13} />
        {m.common_action_delete()}
      </Button>
    {/snippet}
  </SettingsBottomBar>
</div>

<QuestionBankCreateSheet
  bind:open={bankSheetOpen}
  {subjects}
  onSuccess={(bank) => {
    activeBankId = bank.id;
  }}
/>

<Dialog bind:open={qtiDialogOpen}>
  <DialogContent class="sm:max-w-lg">
    {#if activeBankId}
      <QtiImportForm
        bankId={activeBankId}
        onSuccess={() => {
          qtiDialogOpen = false;
        }}
        onCancel={() => (qtiDialogOpen = false)}
      />
    {/if}
  </DialogContent>
</Dialog>

<Dialog bind:open={questionsDialogOpen}>
  <DialogContent class="sm:max-w-2xl">
    <div class="space-y-3">
      <div class="flex items-center justify-between gap-2">
        <h2 class="text-sm font-semibold">{m.learning_banks_title()}</h2>
        <Button
          size="sm"
          variant="outline"
          onclick={() => {
            questionsDialogOpen = false;
            qtiDialogOpen = true;
          }}
        >
          <Plus size={14} />
          {m.learning_import_qti_title()}
        </Button>
      </div>
      <div class="h-72">
        <OrbisGrid
          columns={questionColumns}
          source={questionRows}
          loading={questionsQuery.isLoading}
          height="100%"
          rtl={getLocale() === "ar"}
          readonly
        />
      </div>
    </div>
  </DialogContent>
</Dialog>
