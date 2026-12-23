<script lang="ts">
import { tick } from "svelte";
import { cn } from "../../../utils.js";

interface Props {
  value?: string;
  length?: number;
  groupLength?: number;
  disabled?: boolean;
  autofocus?: boolean;
  invalid?: boolean;
  autocomplete?: string;
  ariaLabelPrefix?: string;
  class?: string;
  onComplete?: (code: string) => void;
  onSubmit?: (code: string) => void;
  onInput?: (code: string) => void;
}

let {
  value = $bindable(""),
  length,
  groupLength = 3,
  disabled = false,
  autofocus = false,
  invalid = false,
  autocomplete = "one-time-code",
  ariaLabelPrefix = "Digit",
  class: className,
  onComplete,
  onSubmit,
  onInput,
}: Props = $props();

const totalLength = $derived(length ?? groupLength * 2);
let inputRefs = $state<Array<HTMLInputElement | null>>([]);

const cleanValue = $derived(value.replace(/\D/g, "").slice(0, totalLength));
const digits = $derived(
  Array.from({ length: totalLength }, (_, index) => cleanValue[index] ?? ""),
);

$effect(() => {
  if (autofocus && !disabled) {
    void tick().then(() => {
      focusFirstEmpty();
    });
  }
});

function focusIndex(index: number) {
  const clamped = Math.max(0, Math.min(totalLength - 1, index));
  void tick().then(() => {
    const el = inputRefs[clamped];
    el?.focus();
    el?.select();
  });
}

function focusFirstEmpty() {
  const nextEmpty = Math.min(cleanValue.length, totalLength - 1);
  focusIndex(nextEmpty);
}

export function focus() {
  focusFirstEmpty();
}

function commit(next: string, nextFocusIndex?: number) {
  const normalized = next.replace(/\D/g, "").slice(0, totalLength);
  value = normalized;
  onInput?.(normalized);
  if (normalized.length === totalLength) {
    onComplete?.(normalized);
  }
  if (nextFocusIndex !== undefined) {
    focusIndex(nextFocusIndex);
  }
}

function handleInput(index: number, raw: string) {
  const pastedDigits = raw.replace(/\D/g, "");
  if (!pastedDigits) {
    const nextChars = [...digits];
    nextChars[index] = "";
    commit(nextChars.join(""));
    return;
  }

  if (pastedDigits.length > 1) {
    const nextChars = [...digits];
    let cursor = index;
    for (const ch of pastedDigits) {
      if (cursor >= totalLength) break;
      nextChars[cursor] = ch;
      cursor++;
    }
    commit(nextChars.join(""), Math.min(cursor, totalLength - 1));
    return;
  }

  const nextChars = [...digits];
  nextChars[index] = pastedDigits;
  const nextCombined = nextChars.join("");
  const targetIndex = index < totalLength - 1 ? index + 1 : totalLength - 1;
  commit(nextCombined, targetIndex);
}

function handlePaste(index: number, event: ClipboardEvent) {
  const pasted = event.clipboardData?.getData("text") ?? "";
  const pastedDigits = pasted.replace(/\D/g, "");
  if (!pastedDigits) return;
  event.preventDefault();

  if (pastedDigits.length >= totalLength) {
    commit(pastedDigits.slice(0, totalLength), totalLength - 1);
    return;
  }

  const nextChars = [...digits];
  let cursor = index;
  for (const ch of pastedDigits) {
    if (cursor >= totalLength) break;
    nextChars[cursor] = ch;
    cursor++;
  }
  commit(nextChars.join(""), Math.min(cursor, totalLength - 1));
}

function handleKeydown(index: number, event: KeyboardEvent) {
  if (event.key === "Backspace") {
    event.preventDefault();
    const nextChars = [...digits];
    if (nextChars[index]) {
      nextChars[index] = "";
      commit(nextChars.join(""), index);
    } else if (index > 0) {
      nextChars[index - 1] = "";
      commit(nextChars.join(""), index - 1);
    }
  } else if (event.key === "ArrowLeft" && index > 0) {
    event.preventDefault();
    focusIndex(index - 1);
  } else if (event.key === "ArrowRight" && index < totalLength - 1) {
    event.preventDefault();
    focusIndex(index + 1);
  } else if (event.key === "Enter" && cleanValue.length === totalLength) {
    event.preventDefault();
    onSubmit?.(cleanValue);
  }
}

const slotClass = $derived(
  cn(
    "input-sunken w-11 h-12 sm:w-12 sm:h-13 rounded-xl border border-border/80 bg-muted/30 dark:bg-muted/20 text-center font-mono text-lg font-semibold text-foreground outline-none transition-all focus-visible:border-primary focus-visible:bg-background focus-visible:ring-2 focus-visible:ring-ring/35 disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50",
    invalid &&
      "border-destructive focus-visible:border-destructive focus-visible:ring-destructive/40",
  ),
);

const groups = $derived.by(() => {
  const size = Math.max(1, groupLength);
  const result: Array<Array<{ digit: string; index: number }>> = [];
  for (let i = 0; i < digits.length; i += size) {
    result.push(
      digits.slice(i, i + size).map((digit, offset) => ({
        digit,
        index: i + offset,
      })),
    );
  }
  return result;
});
</script>

<div
  data-slot="otp-input"
  dir="ltr"
  class={cn("inline-flex items-center justify-center gap-4", className)}
>
  {#each groups as group, groupIdx (groupIdx)}
    <div class="inline-flex items-center gap-2">
      {#each group as { digit, index } (index)}
        <input
          bind:this={inputRefs[index]}
          data-slot="otp-input-slot"
          type="text"
          inputmode="numeric"
          pattern="[0-9]*"
          autocomplete={index === 0 ? (autocomplete as AutoFill) : "off"}
          maxlength={totalLength}
          aria-label={`${ariaLabelPrefix} ${index + 1}`}
          aria-invalid={invalid || undefined}
          {disabled}
          value={digit}
          onfocus={(e) => e.currentTarget.select()}
          oninput={(e) => handleInput(index, e.currentTarget.value)}
          onpaste={(e) => handlePaste(index, e)}
          onkeydown={(e) => handleKeydown(index, e)}
          class={slotClass}
        />
      {/each}
    </div>
  {/each}
</div>
