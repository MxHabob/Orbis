<script lang="ts">
import { tick } from "svelte";
import { cn } from "../../../utils.js";

interface Props {
  value?: string;
  groupLength?: number;
  separator?: string;
  disabled?: boolean;
  autofocus?: boolean;
  invalid?: boolean;
  autocomplete?: string;
  firstGroupLabel?: string;
  secondGroupLabel?: string;
  class?: string;
  onComplete?: (code: string) => void;
  onSubmit?: (code: string) => void;
  onInput?: (code: string) => void;
}

let {
  value = $bindable(""),
  groupLength = 3,
  separator = "-",
  disabled = false,
  autofocus = false,
  invalid = false,
  autocomplete = "one-time-code",
  firstGroupLabel = "Verification code first part",
  secondGroupLabel = "Verification code second part",
  class: className,
  onComplete,
  onSubmit,
  onInput,
}: Props = $props();

let input1 = $state<HTMLInputElement | null>(null);
let input2 = $state<HTMLInputElement | null>(null);

const totalLength = $derived(groupLength * 2);
const cleanValue = $derived(value.replace(/\D/g, "").slice(0, totalLength));
const part1 = $derived(cleanValue.slice(0, groupLength));
const part2 = $derived(cleanValue.slice(groupLength, totalLength));
const placeholderText = $derived("0".repeat(groupLength));

$effect(() => {
  if (autofocus && !disabled) {
    void tick().then(() => {
      input1?.focus();
    });
  }
});

export function focus() {
  if (part1.length < groupLength) {
    input1?.focus();
  } else {
    input2?.focus();
  }
}

function updateCombined(next: string, shouldFocusSecond = false) {
  const normalized = next.replace(/\D/g, "").slice(0, totalLength);
  value = normalized;
  onInput?.(normalized);
  if (normalized.length === totalLength) {
    onComplete?.(normalized);
  }
  if (shouldFocusSecond) {
    void tick().then(() => {
      input2?.focus();
    });
  }
}

function handleInput(group: 1 | 2, raw: string) {
  const digits = raw.replace(/\D/g, "");
  if (group === 1) {
    if (digits.length > groupLength) {
      updateCombined(digits, true);
      return;
    }
    const next = `${digits}${part2}`;
    updateCombined(next, digits.length === groupLength);
  } else {
    const trimmed = digits.slice(0, groupLength);
    updateCombined(`${part1}${trimmed}`, false);
  }
}

function handlePaste(event: ClipboardEvent) {
  const pasted = event.clipboardData?.getData("text") ?? "";
  const digits = pasted.replace(/\D/g, "");
  if (!digits) return;
  event.preventDefault();
  const sliced = digits.slice(0, totalLength);
  updateCombined(sliced, sliced.length >= groupLength);
  if (sliced.length < groupLength) {
    void tick().then(() => {
      input1?.focus();
    });
  }
}

function handleKeydown(group: 1 | 2, event: KeyboardEvent) {
  if (event.key === "Backspace" && group === 2 && part2.length === 0) {
    event.preventDefault();
    updateCombined(part1.slice(0, -1), false);
    void tick().then(() => {
      input1?.focus();
    });
  } else if (
    event.key === "ArrowLeft" &&
    group === 2 &&
    (input2?.selectionStart ?? 0) === 0
  ) {
    event.preventDefault();
    input1?.focus();
  } else if (
    event.key === "ArrowRight" &&
    group === 1 &&
    (input1?.selectionStart ?? 0) === part1.length
  ) {
    event.preventDefault();
    input2?.focus();
  } else if (event.key === "Enter" && cleanValue.length === totalLength) {
    event.preventDefault();
    onSubmit?.(cleanValue);
  }
}

const inputBaseClass = $derived(
  cn(
    "input-sunken dark:bg-input/30 disabled:bg-input/50 dark:disabled:bg-input/80 h-11 w-28 rounded-md px-3 py-1 text-center font-mono text-xl font-bold tracking-[0.3em] text-foreground placeholder:text-muted-foreground/40 outline-none transition-colors focus-visible:ring-2 focus-visible:ring-ring disabled:pointer-events-none disabled:cursor-not-allowed disabled:opacity-50",
    invalid && "border-destructive focus-visible:ring-destructive/40",
  ),
);
</script>

<div
  data-slot="otp-input"
  dir="ltr"
  class={cn("inline-flex items-center justify-center gap-2.5", className)}
>
  <input
    bind:this={input1}
    data-slot="otp-input-group"
    type="text"
    inputmode="numeric"
    pattern="[0-9]*"
    autocomplete={autocomplete as AutoFill}
    maxlength={totalLength}
    placeholder={placeholderText}
    aria-label={firstGroupLabel}
    aria-invalid={invalid || undefined}
    {disabled}
    value={part1}
    oninput={(e) => handleInput(1, e.currentTarget.value)}
    onpaste={handlePaste}
    onkeydown={(e) => handleKeydown(1, e)}
    class={inputBaseClass}
  />
  <span
    data-slot="otp-input-separator"
    aria-hidden="true"
    class="text-xl font-mono font-bold text-muted-foreground select-none"
  >
    {separator}
  </span>
  <input
    bind:this={input2}
    data-slot="otp-input-group"
    type="text"
    inputmode="numeric"
    pattern="[0-9]*"
    maxlength={groupLength}
    placeholder={placeholderText}
    aria-label={secondGroupLabel}
    aria-invalid={invalid || undefined}
    {disabled}
    value={part2}
    oninput={(e) => handleInput(2, e.currentTarget.value)}
    onpaste={handlePaste}
    onkeydown={(e) => handleKeydown(2, e)}
    class={inputBaseClass}
  />
</div>
