<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import { FormField, LoadingIndicator } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { Check, ChevronLeft, ChevronRight } from "@orbis/icons";
import PeriodSelect from "./period-select.svelte";
import type { MinistrySyncState } from "../ministry-sync-state.svelte";

let {
  orgId,
  syncState,
}: {
  orgId: string;
  syncState: MinistrySyncState;
} = $props();

const isAr = $derived(getLocale() === "ar");
</script>

<Card>
  <CardHeader class="border-b border-border/60 px-4 py-4 sm:px-6">
    <CardTitle class="text-base">{m.ministry_sync_step_setup()}</CardTitle>
  </CardHeader>
  <CardContent class="p-4 sm:p-6">
    <form
      onsubmit={(e) => {
        e.preventDefault();
        void syncState.saveAndPreview();
      }}
      class="grid gap-5 sm:grid-cols-2"
    >
      <FormField
        id="ministry-office"
        label={m.ministry_sync_office_label()}
        error={syncState.form.errors.office_code?.[0]}
        required
      >
        {#snippet children()}
          <Select
            type="single"
            value={syncState.form.values.office_code}
            onValueChange={(val) => syncState.selectOffice(val)}
          >
            <SelectTrigger id="ministry-office" class="h-10 text-xs">
              {syncState.selectedOfficeLabel}
            </SelectTrigger>
            <SelectContent>
              {#each syncState.offices as office (office.code)}
                <SelectItem value={office.code}>
                  {isAr
                    ? `${office.region_ar} — ${office.name_ar}`
                    : `${office.region_en} — ${office.name}`}
                </SelectItem>
              {/each}
            </SelectContent>
          </Select>
        {/snippet}
      </FormField>

      <FormField
        id="sync-period"
        label={m.ministry_sync_period_label()}
        error={syncState.form.errors.period_id?.[0]}
        required
      >
        {#snippet children()}
          <PeriodSelect
            id="sync-period"
            {orgId}
            items={syncState.periods}
            value={syncState.form.values.period_id || null}
            placeholder={m.ministry_sync_period_label()}
            onchange={(val) => syncState.selectPeriod(val)}
          />
        {/snippet}
      </FormField>

      <FormField
        id="ministry-school-code"
        label={m.ministry_sync_school_code_label()}
        error={syncState.form.errors.school_code?.[0]}
        required
      >
        {#snippet children()}
          <Input
            id="ministry-school-code"
            value={syncState.form.values.school_code}
            oninput={(e) => syncState.form.setField("school_code", e.currentTarget.value)}
            onblur={() => syncState.form.markTouched("school_code")}
            dir="ltr"
            placeholder="SCH-YE-001"
            class="h-10 font-mono text-xs"
          />
        {/snippet}
      </FormField>

      <FormField
        id="ministry-sync-secret"
        label={m.ministry_sync_secret_label()}
        error={syncState.form.errors.sync_secret?.[0]}
        required
      >
        {#snippet children()}
          <Input
            id="ministry-sync-secret"
            type="password"
            value={syncState.form.values.sync_secret ?? ""}
            oninput={(e) => syncState.form.setField("sync_secret", e.currentTarget.value)}
            dir="ltr"
            class="h-10 font-mono text-xs"
          />
        {/snippet}
      </FormField>

      <div class="sm:col-span-2 flex flex-wrap items-center justify-end gap-2 pt-2">
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={!syncState.configQuery.data || syncState.isTestingConn}
          onclick={() => void syncState.testConnection()}
        >
          {#if syncState.isTestingConn}
            <LoadingIndicator size={14} />
          {:else}
            <Check size={14} />
          {/if}
          {m.ministry_sync_test_conn()}
        </Button>

        <Button type="submit" variant="lime" size="sm" disabled={syncState.isProceeding}>
          {#if syncState.isProceeding}
            <LoadingIndicator size={14} />
          {:else if isAr}
            <ChevronLeft size={14} />
          {:else}
            <ChevronRight size={14} />
          {/if}
          {m.ministry_sync_next_preview()}
        </Button>
      </div>
    </form>
  </CardContent>
</Card>
