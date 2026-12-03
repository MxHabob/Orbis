<!--
@component ClassCreateSheet
A slide-over Sheet component for creating (single or bulk) or editing an academic class/section.
Uses the shared @orbis/ui/sheet component.
-->
<script lang="ts">
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@orbis/ui/sheet";
import { Tabs, TabsList, TabsTrigger } from "@orbis/ui/tabs";
import ClassForm from "./class-form.svelte";
import ClassBulkForm from "./class-bulk-form.svelte";
import * as m from "$lib/paraglide/messages";
import type { SectionDto } from "$lib/api";

type CreateMode = "single" | "bulk";

let {
  open = $bindable(false),
  orgId,
  section,
  initialMode = "single",
  onSuccess,
}: {
  open: boolean;
  orgId: string;
  section?: SectionDto | null;
  initialMode?: CreateMode;
  onSuccess: () => void;
} = $props();

const isEdit = $derived(!!section);
let mode = $state<CreateMode>("single");

$effect(() => {
  if (open) {
    mode = isEdit ? "single" : initialMode;
  }
});

const activeMode = $derived(isEdit ? "single" : mode);
</script>

<Sheet bind:open>
	<SheetContent
		contentClass={activeMode === "bulk"
			? "data-[side=end]:sm:!max-w-xl"
			: "data-[side=end]:sm:!max-w-md"}
		class="flex flex-col h-full overflow-hidden p-0 gap-0"
	>
		{#if isEdit}
			{#key section?.id ?? "__edit__"}
				<ClassForm
					{orgId}
					{section}
					onSuccess={() => {
						open = false;
						onSuccess();
					}}
					onCancel={() => (open = false)}
				/>
			{/key}
		{:else}
			<SheetHeader
				class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0 flex flex-col gap-3"
			>
				<SheetTitle class="text-xl font-bold text-foreground pe-8">
					{activeMode === "bulk"
						? m.academics_class_bulk_title()
						: m.academics_class_sheet_title()}
				</SheetTitle>

				<Tabs
					value={activeMode}
					onValueChange={(value) => {
						if (value === "single" || value === "bulk") {
							mode = value;
						}
					}}
				>
					<TabsList class="grid w-full grid-cols-2">
						<TabsTrigger value="single">
							{m.academics_class_bulk_mode_single()}
						</TabsTrigger>
						<TabsTrigger value="bulk">
							{m.academics_class_bulk_mode_bulk()}
						</TabsTrigger>
					</TabsList>
				</Tabs>
			</SheetHeader>

			<div class="flex-1 min-h-0 overflow-hidden">
				{#if activeMode === "bulk"}
					<ClassBulkForm
						{orgId}
						showHeader={false}
						onSuccess={() => {
							open = false;
							onSuccess();
						}}
						onCancel={() => (open = false)}
					/>
				{:else}
					<ClassForm
						{orgId}
						showHeader={false}
						onSuccess={() => {
							open = false;
							onSuccess();
						}}
						onCancel={() => (open = false)}
					/>
				{/if}
			</div>
		{/if}
	</SheetContent>
</Sheet>
