<script lang="ts">
import { api, extractErrorMessage, queryClient, queryKeys } from "$lib/api";
import * as m from "$lib/paraglide/messages";
import { toast } from "@orbis/ui";
import { Button } from "@orbis/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";

let {
  open = $bindable(false),
  entryId,
  number,
  title,
  onreversed,
}: {
  open?: boolean;
  entryId: string;
  number: string;
  title: string;
  onreversed: () => void | Promise<void>;
} = $props();

let reason = $state("");
let error = $state("");
let pending = $state(false);

async function submit(event: SubmitEvent) {
  event.preventDefault();
  const value = reason.trim();
  if (!value || pending) return;
  pending = true;
  error = "";
  try {
    await api.reverseJournalEntry(entryId, { reason: value });
  } catch (cause) {
    error =
      extractErrorMessage(cause) || m.finance_ui_journal_entry_reverse_failed();
    return;
  } finally {
    pending = false;
  }
  open = false;
  toast.success(m.finance_ui_journal_entry_reversed_success());
  void queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
  await onreversed();
}
</script>

<Dialog bind:open>
  <DialogContent>
    <DialogHeader>
      <DialogTitle>{title}</DialogTitle>
      <DialogDescription>{m.finance_ui_reverse_journal_entry_confirm({ number })}</DialogDescription>
    </DialogHeader>
    <form class="space-y-4" onsubmit={submit}>
      <div class="space-y-2">
        <Label for="finance-reversal-reason">{m.finance_ui_receipt_correction_reason()}</Label>
        <Input id="finance-reversal-reason" bind:value={reason} maxlength={500} required disabled={pending} />
      </div>
      {#if error}<p role="alert" class="text-sm text-destructive">{error}</p>{/if}
      <DialogFooter>
        <Button type="button" variant="outline" disabled={pending} onclick={() => (open = false)}>{m.finance_ui_cancel()}</Button>
        <Button type="submit" variant="destructive" disabled={pending || !reason.trim()}>{title}</Button>
      </DialogFooter>
    </form>
  </DialogContent>
</Dialog>
