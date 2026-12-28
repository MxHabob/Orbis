<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { FormField, LoadingIndicator, toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Switch } from "@orbis/ui/switch";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import {
  Sheet,
  SheetContent,
  SheetFooter,
  SheetHeader,
  SheetTitle,
} from "@orbis/ui/sheet";
import { Eye, Lock } from "@orbis/icons";
import {
  api,
  extractErrorMessage,
  type GenerateSecretsRequest,
  type SecretPreviewDto,
} from "#lib/api";

let {
  open = $bindable(false),
  sessionId,
  onGenerated,
}: {
  open: boolean;
  sessionId: string;
  onGenerated: () => void | Promise<void>;
} = $props();

const isArabic = $derived(getLocale() === "ar");

let format = $state<"numeric" | "alpha" | "alphanumeric">("numeric");
let generationMode = $state<"sequential" | "random">("sequential");
let length = $state("0");
let startNumber = $state("100");
let step = $state("1");
let shuffleSequential = $state(false);
let prefix = $state("");
let suffix = $state("");
let excludeAmbiguous = $state(true);
let excludeDeprived = $state(true);
let conflictMode = $state<
  "regenerate_all" | "skip_existing" | "fill_missing_only"
>("regenerate_all");

let isPreviewing = $state(false);
let isGenerating = $state(false);
let preview = $state<SecretPreviewDto | null>(null);

function handleModeChange(mode: string) {
  if (mode === "random") {
    generationMode = "random";
    if (Number.parseInt(length, 10) < 2) length = "4";
  } else {
    generationMode = "sequential";
    format = "numeric";
  }
  preview = null;
}

function buildRequest(): GenerateSecretsRequest {
  const parsedLen = Number.parseInt(length, 10);
  const parsedStart = Number.parseInt(startNumber, 10);
  const parsedStep = Number.parseInt(step, 10);
  const resolvedLength =
    generationMode === "sequential"
      ? Number.isFinite(parsedLen) && parsedLen >= 0 && parsedLen <= 16
        ? parsedLen
        : 0
      : Number.isFinite(parsedLen) && parsedLen >= 2 && parsedLen <= 16
        ? parsedLen
        : 4;
  return {
    exam_session_id: sessionId,
    scope: "session",
    format,
    generation_mode: generationMode,
    length: resolvedLength,
    start_number:
      Number.isFinite(parsedStart) && parsedStart >= 0 ? parsedStart : 100,
    step: Number.isFinite(parsedStep) && parsedStep >= 1 ? parsedStep : 1,
    shuffle_sequential: shuffleSequential,
    prefix: prefix.trim() || null,
    suffix: suffix.trim() || null,
    exclude_ambiguous_chars: excludeAmbiguous,
    exclude_deprived: excludeDeprived,
    conflict_mode: conflictMode,
  };
}

async function handlePreview() {
  if (!sessionId) return;
  isPreviewing = true;
  try {
    preview = await api.previewSecrets(buildRequest());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isPreviewing = false;
  }
}

async function handleGenerate(event: SubmitEvent) {
  event.preventDefault();
  if (!sessionId) return;
  isGenerating = true;
  try {
    await api.generateSecrets(buildRequest());
    preview = null;
    open = false;
    await onGenerated();
    toast.success(m.common_grades_save_success());
  } catch (err) {
    toast.error(extractErrorMessage(err));
  } finally {
    isGenerating = false;
  }
}
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-lg"
    class="flex h-full flex-col overflow-hidden p-0 text-start select-none"
  >
    <SheetHeader class="shrink-0 border-b border-border px-5 py-4">
      <SheetTitle class="text-sm font-semibold text-foreground">
        {m.exams_secret_gen_title()}
      </SheetTitle>
    </SheetHeader>

    <form
      onsubmit={handleGenerate}
      class="flex flex-1 flex-col overflow-hidden"
    >
      <div class="flex flex-1 flex-col gap-4 overflow-y-auto p-5">
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <FormField id="secret-mode" label={m.exams_secret_gen_mode()}>
            {#snippet children()}
              <Select
                type="single"
                value={generationMode}
                onValueChange={handleModeChange}
              >
                <SelectTrigger id="secret-mode" class="h-9 text-xs">
                  {generationMode === "random"
                    ? m.exams_secret_gen_mode_random()
                    : m.exams_secret_gen_mode_sequential()}
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="sequential">
                    {m.exams_secret_gen_mode_sequential()}
                  </SelectItem>
                  <SelectItem value="random">
                    {m.exams_secret_gen_mode_random()}
                  </SelectItem>
                </SelectContent>
              </Select>
            {/snippet}
          </FormField>

          <FormField id="secret-format" label={m.exams_secret_gen_format()}>
            {#snippet children()}
              <Select
                type="single"
                bind:value={format}
                disabled={generationMode === "sequential"}
              >
                <SelectTrigger id="secret-format" class="h-9 text-xs">
                  {format === "numeric"
                    ? m.exams_secret_gen_format_numeric()
                    : format === "alpha"
                      ? m.exams_secret_gen_format_alpha()
                      : m.exams_secret_gen_format_alphanumeric()}
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="numeric">
                    {m.exams_secret_gen_format_numeric()}
                  </SelectItem>
                  <SelectItem value="alpha">
                    {m.exams_secret_gen_format_alpha()}
                  </SelectItem>
                  <SelectItem value="alphanumeric">
                    {m.exams_secret_gen_format_alphanumeric()}
                  </SelectItem>
                </SelectContent>
              </Select>
            {/snippet}
          </FormField>
        </div>

        {#if generationMode === "sequential"}
          <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <FormField id="secret-start" label={m.exams_secret_gen_start()}>
              {#snippet children()}
                <Input
                  id="secret-start"
                  type="number"
                  min={0}
                  bind:value={startNumber}
                  class="h-9 font-mono text-xs"
                />
              {/snippet}
            </FormField>
            <FormField id="secret-step" label={m.exams_secret_gen_step()}>
              {#snippet children()}
                <Input
                  id="secret-step"
                  type="number"
                  min={1}
                  bind:value={step}
                  class="h-9 font-mono text-xs"
                />
              {/snippet}
            </FormField>
          </div>
        {/if}

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <FormField id="secret-length" label={m.exams_secret_gen_length()}>
            {#snippet children()}
              <Input
                id="secret-length"
                type="number"
                min={generationMode === "sequential" ? 0 : 2}
                max={16}
                bind:value={length}
                class="h-9 font-mono text-xs"
              />
            {/snippet}
          </FormField>

          <FormField id="secret-prefix" label={m.exams_secret_gen_prefix()}>
            {#snippet children()}
              <Input
                id="secret-prefix"
                bind:value={prefix}
                placeholder="S-"
                class="h-9 font-mono text-xs"
              />
            {/snippet}
          </FormField>

          <FormField id="secret-suffix" label={m.exams_secret_gen_suffix()}>
            {#snippet children()}
              <Input
                id="secret-suffix"
                bind:value={suffix}
                class="h-9 font-mono text-xs"
              />
            {/snippet}
          </FormField>
        </div>

        <FormField id="secret-conflict" label={m.exams_secret_gen_conflict()}>
          {#snippet children()}
            <Select type="single" bind:value={conflictMode}>
              <SelectTrigger id="secret-conflict" class="h-9 text-xs">
                {conflictMode === "skip_existing"
                  ? m.exams_secret_gen_conflict_skip()
                  : conflictMode === "fill_missing_only"
                    ? m.exams_secret_gen_conflict_fill()
                    : m.exams_secret_gen_conflict_regen()}
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="regenerate_all">
                  {m.exams_secret_gen_conflict_regen()}
                </SelectItem>
                <SelectItem value="skip_existing">
                  {m.exams_secret_gen_conflict_skip()}
                </SelectItem>
                <SelectItem value="fill_missing_only">
                  {m.exams_secret_gen_conflict_fill()}
                </SelectItem>
              </SelectContent>
            </Select>
          {/snippet}
        </FormField>

        <div class="space-y-2">
          {#if generationMode === "sequential"}
            <div class="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-muted/20 px-3 py-2">
              <span class="text-xs text-foreground">
                {m.exams_secret_gen_shuffle()}
              </span>
              <Switch bind:checked={shuffleSequential} />
            </div>
          {:else}
            <div class="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-muted/20 px-3 py-2">
              <span class="text-xs text-foreground">
                {m.exams_secret_gen_exclude_ambiguous()}
              </span>
              <Switch bind:checked={excludeAmbiguous} />
            </div>
          {/if}
          <div class="flex items-center justify-between gap-2 rounded-md border border-border/60 bg-muted/20 px-3 py-2">
            <span class="text-xs text-foreground">
              {m.exams_secret_gen_exclude_deprived()}
            </span>
            <Switch bind:checked={excludeDeprived} />
          </div>
        </div>

        {#if preview}
          <div class="space-y-2 rounded-md border border-border bg-card p-3">
            <p class="text-xs font-medium text-foreground">
              {m.exams_secret_gen_preview_summary({
                total: preview.total_candidates,
                toAssign: preview.to_assign,
                existing: preview.already_assigned,
                excluded: preview.excluded_count,
              })}
            </p>
            {#if preview.warnings.length > 0}
              <div class="space-y-1 text-[11px] text-amber-600 dark:text-amber-400">
                {#each preview.warnings as warn}
                  <p>{warn}</p>
                {/each}
              </div>
            {/if}
            {#if preview.items.length > 0}
              <div class="max-h-48 overflow-y-auto rounded border border-border/60">
                <table class="w-full text-xs">
                  <tbody>
                    {#each preview.items.slice(0, 20) as item (item.student_id)}
                      <tr class="border-b border-border/40 last:border-b-0">
                        <td class="px-2 py-1.5 text-foreground">
                          {isArabic
                            ? item.student_name_ar || item.student_name
                            : item.student_name}
                        </td>
                        <td class="px-2 py-1.5 text-muted-foreground">
                          {item.section_name ?? "—"}
                        </td>
                        <td class="px-2 py-1.5 text-end font-mono font-semibold text-primary">
                          {item.secret_number}
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
            {/if}
          </div>
        {/if}
      </div>

      <SheetFooter class="shrink-0 flex-row items-center justify-between gap-2 border-t border-border px-5 py-3.5">
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={isPreviewing || isGenerating}
          onclick={handlePreview}
        >
          {#if isPreviewing}
            <LoadingIndicator size={12} />
          {:else}
            <Eye size={13} />
          {/if}
          {m.exams_secret_gen_preview_btn()}
        </Button>

        <div class="flex items-center gap-2">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            onclick={() => (open = false)}
          >
            {m.common_action_cancel()}
          </Button>
          <Button
            type="submit"
            variant="lime"
            size="sm"
            disabled={isGenerating || isPreviewing}
          >
            {#if isGenerating}
              <LoadingIndicator size={12} />
            {:else}
              <Lock size={13} />
            {/if}
            {m.exams_secret_generate_btn()}
          </Button>
        </div>
      </SheetFooter>
    </form>
  </SheetContent>
</Sheet>
