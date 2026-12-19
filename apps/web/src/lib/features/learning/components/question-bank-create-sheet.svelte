<script lang="ts">
import type { SubjectDto } from "#lib/api";
import type { LmsQuestionBankDto } from "#lib/api/domains/learning";
import { Sheet, SheetContent } from "@orbis/ui/sheet";
import QuestionBankForm from "./question-bank-form.svelte";

let {
  open = $bindable(false),
  subjects = [],
  onSuccess,
}: {
  open: boolean;
  subjects?: SubjectDto[];
  onSuccess: (bank: LmsQuestionBankDto) => void;
} = $props();
</script>

<Sheet bind:open>
  <SheetContent
    contentClass="data-[side=end]:sm:!max-w-xl"
    class="flex flex-col h-full overflow-hidden p-0 gap-0"
  >
    <QuestionBankForm
      {subjects}
      onSuccess={(bank) => {
        open = false;
        onSuccess(bank);
      }}
      onCancel={() => (open = false)}
    />
  </SheetContent>
</Sheet>
