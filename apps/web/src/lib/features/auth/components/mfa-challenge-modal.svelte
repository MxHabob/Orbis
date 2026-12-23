<script lang="ts">
import { LoadingIndicator, toast } from "@orbis/ui";
import * as m from "#lib/paraglide/messages";
import {
  Dialog,
  DialogContent,
  DialogTitle,
  DialogDescription,
} from "@orbis/ui/dialog";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { OtpInput } from "@orbis/ui/otp-input";
import { Label } from "@orbis/ui/label";
import { Checkbox } from "@orbis/ui/checkbox";
import type { LoginResponse } from "#lib/api";
import { createMfaChallengeMutation } from "../queries";

interface Props {
  open: boolean;
  mfaToken: string;
  onSuccess: (res: LoginResponse & { token: string }) => void | Promise<void>;
  onClose: () => void;
}

let { open = $bindable(false), mfaToken, onSuccess, onClose }: Props = $props();

const mfaChallenge = createMfaChallengeMutation();
let otpCode = $state("");
let recoveryCode = $state("");
let rememberDevice = $state(true);
let isSubmitting = $derived(mfaChallenge.isPending);
let isRecoveryMode = $state(false);
let errorMessage = $state<string | null>(null);

const code = $derived(isRecoveryMode ? recoveryCode : otpCode);
const canSubmit = $derived(
  isRecoveryMode ? recoveryCode.trim().length >= 6 : otpCode.length === 6,
);

async function handleSubmitChallenge() {
  if (!canSubmit || !mfaToken || isSubmitting) return;
  errorMessage = null;
  try {
    const res = await mfaChallenge.mutateAsync({
      mfa_token: mfaToken,
      code: code.trim(),
      remember_device: rememberDevice,
      device_id:
        "desktop-client-" +
        navigator.userAgent.replace(/[^a-zA-Z0-9]/g, "").slice(0, 16),
    });
    if (!res.token) {
      throw new Error(m.common_mfa_challenge_invalid_code());
    }
    await onSuccess({ ...res, token: res.token });
    toast.success(m.common_mfa_challenge_success());
    open = false;
  } catch (err: unknown) {
    const message =
      err instanceof Error && err.message
        ? err.message
        : m.common_mfa_challenge_invalid_code();
    errorMessage = message;
    toast.error(message);
  }
}
</script>

<Dialog bind:open onOpenChange={(val) => !val && onClose()}>
  <DialogContent class="sm:max-w-[420px] p-5 font-sans gap-4">
    <!-- Centered Header -->
    <div class="flex flex-col items-center text-center gap-2.5 pt-1">
      <div class="space-y-1">
        <DialogTitle class="text-base font-semibold tracking-tight text-foreground">
          {m.common_mfa_challenge_dialog_title()}
        </DialogTitle>
        <DialogDescription class="text-xs text-muted-foreground leading-relaxed max-w-xs mx-auto">
          {m.common_mfa_enroll_verify_info()}
        </DialogDescription>
      </div>
    </div>

    <div class="flex flex-col gap-4">
      <div class="flex justify-center py-1">
        {#if isRecoveryMode}
          <Input
            type="text"
            maxlength={35}
            placeholder="XXXXXXXX-XXXXXXXX-XXXXXXXX-XXXXXXXX"
            bind:value={recoveryCode}
            dir="ltr"
            onkeydown={(e) => {
              if (e.key === "Enter" && canSubmit && !isSubmitting) {
                e.preventDefault();
                void handleSubmitChallenge();
              }
            }}
            class="w-full text-center tracking-[0.2em] font-mono text-base font-bold h-11"
          />
        {:else}
          <OtpInput
            bind:value={otpCode}
            autofocus={open}
            invalid={Boolean(errorMessage)}
            disabled={isSubmitting}
            onInput={() => { errorMessage = null; }}
            onComplete={() => {
              void handleSubmitChallenge();
            }}
            onSubmit={() => {
              void handleSubmitChallenge();
            }}
          />
        {/if}
      </div>

      {#if errorMessage}
        <div class="px-3 py-2 rounded-md bg-destructive/10 border border-destructive/20 text-xs text-destructive text-center font-medium">
          {errorMessage}
        </div>
      {/if}

      <div class="flex items-center justify-center gap-2 select-none">
        <Checkbox id="remember_device" bind:checked={rememberDevice} />
        <Label for="remember_device" class="text-xs text-muted-foreground cursor-pointer font-normal">
          {m.common_mfa_challenge_remember_device()}
        </Label>
      </div>

      <div class="flex flex-col gap-2 pt-1">
        <Button
          size="default"
          class="w-full h-10 text-xs font-semibold gap-2"
          disabled={!canSubmit || isSubmitting}
          onclick={handleSubmitChallenge}
        >
          {#if isSubmitting}
            <LoadingIndicator size={15} class="h-3.5 w-3.5" />
          {/if}
          <span>{m.common_mfa_challenge_submit_btn()}</span>
        </Button>

        <Button
          type="button"
          variant="outline"
          size="default"
          class="w-full h-10 text-xs font-medium"
          disabled={isSubmitting}
          onclick={() => {
            isRecoveryMode = !isRecoveryMode;
            otpCode = "";
            recoveryCode = "";
            errorMessage = null;
          }}
        >
          {isRecoveryMode ? m.common_mfa_challenge_use_totp() : m.common_mfa_challenge_use_recovery()}
        </Button>
      </div>
    </div>
  </DialogContent>
</Dialog>
