<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Input } from "@orbis/ui/input";
import { toast } from "@orbis/ui";
import { api } from "$lib/api";
import type {
  LmsQuestionBankDto,
  LmsQuestionDto,
} from "$lib/api/domains/learning";

let bankTitle = $state("");
let createdBank = $state<LmsQuestionBankDto | null>(null);
let qtiXml = $state(`<assessmentItem identifier="Q1" title="Sample Question">
  <itemBody>
    <choiceInteraction responseIdentifier="RESPONSE" maxChoices="1">
      <prompt>What is 2 + 2?</prompt>
    </choiceInteraction>
  </itemBody>
</assessmentItem>`);
let importedQuestion = $state<LmsQuestionDto | null>(null);
let isBusy = $state(false);

async function createBank() {
  if (!bankTitle.trim() || isBusy) return;
  isBusy = true;
  try {
    createdBank = await api.createLearningQuestionBank({
      title: bankTitle.trim(),
    });
    bankTitle = "";
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isBusy = false;
  }
}

async function importQti() {
  if (!createdBank || !qtiXml.trim() || isBusy) return;
  isBusy = true;
  try {
    importedQuestion = await api.importLearningQtiQuestion(createdBank.id, {
      xml: qtiXml,
      default_points: "5",
    });
  } catch (err) {
    toast.error(
      err instanceof Error ? err.message : m.learning_error_generic(),
    );
  } finally {
    isBusy = false;
  }
}
</script>

<svelte:head>
  <title>{m.learning_banks_title()} | {m.learning_title()}</title>
</svelte:head>

<div class="h-full overflow-y-auto p-6">
  <div class="mx-auto max-w-4xl space-y-6">
    <div>
      <h1 class="text-xl font-semibold">{m.learning_banks_title()}</h1>
      <p class="text-sm text-muted-foreground">
        {m.learning_banks_subtitle()}
      </p>
    </div>

    <Card>
      <CardHeader>
        <CardTitle>{m.learning_create_bank()}</CardTitle>
      </CardHeader>
      <CardContent class="flex flex-wrap items-center gap-3">
        <Input placeholder={m.learning_bank_title_placeholder()} bind:value={bankTitle} class="max-w-xs" />
        <Button onclick={createBank} disabled={isBusy || !bankTitle.trim()}>
          {m.learning_create_bank()}
        </Button>
        {#if createdBank}
          <Badge variant="secondary">{m.learning_active_bank()}: {createdBank.title}</Badge>
        {/if}
      </CardContent>
    </Card>

    <Card>
      <CardHeader>
        <CardTitle>{m.learning_import_qti_title()}</CardTitle>
      </CardHeader>
      <CardContent class="space-y-3">
        <textarea
          bind:value={qtiXml}
          rows="7"
          class="w-full rounded-md border border-border bg-background p-3 font-mono text-xs"
        ></textarea>
        <div class="flex items-center gap-3">
          <Button onclick={importQti} disabled={!createdBank || isBusy}>
            {m.learning_import_into_bank()}
          </Button>
          {#if importedQuestion}
            <Badge variant="outline">
              {importedQuestion.question_type} ({importedQuestion.default_points})
            </Badge>
          {/if}
        </div>
      </CardContent>
    </Card>
  </div>
</div>
