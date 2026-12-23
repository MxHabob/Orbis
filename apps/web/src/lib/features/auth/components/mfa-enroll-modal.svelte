<script lang="ts">
import QRCode from "qrcode";
import { LoadingIndicator, toast } from "@orbis/ui";
import * as m from "#lib/paraglide/messages";
import {
  Dialog,
  DialogContent,
  DialogTitle,
  DialogDescription,
} from "@orbis/ui/dialog";
import { Button } from "@orbis/ui/button";
import { OtpInput } from "@orbis/ui/otp-input";
import CopyableInput from "#lib/shared/components/copyable-input.svelte";
import { api, type MfaEnrollResponse } from "#lib/api";
import { authStore } from "#lib/stores";
import {
  ArrowRight,
  Check,
  Clipboard,
  Download,
  UserBadgeCheck,
} from "@orbis/icons";

interface Props {
  open: boolean;
  onSuccess: () => void;
  onClose?: () => void;
}

let { open = $bindable(false), onSuccess, onClose }: Props = $props();

let step = $state<"qr" | "verify" | "codes">("qr");
let isLoading = $state(false);
let isSubmitting = $state(false);
let enrollData = $state<MfaEnrollResponse | null>(null);
let qrDataUrl = $state<string>("");
let copiedCodes = $state(false);
let verifyCode = $state("");
let recoveryCodes = $state<string[]>([]);
let errorMessage = $state<string | null>(null);

async function generateQrDataUrl(uri: string): Promise<string> {
  const svg = await QRCode.toString(uri, {
    type: "svg",
    width: 180,
    margin: 1,
    color: {
      dark: "#000000",
      light: "#ffffff",
    },
  });
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

async function startEnrollment() {
  isLoading = true;
  errorMessage = null;
  step = "qr";
  verifyCode = "";
  try {
    const res = await api.mfaEnroll({ factor_name: "Authenticator App" });
    enrollData = res;
    recoveryCodes = [];
    if (res.qr_code_uri) {
      qrDataUrl = await generateQrDataUrl(res.qr_code_uri);
    }
  } catch (err: unknown) {
    const message =
      err instanceof Error && err.message
        ? err.message
        : m.auth_ui_mfa_enrollment_failed();
    errorMessage = message;
    toast.error(message);
  } finally {
    isLoading = false;
  }
}

$effect(() => {
  if (open && !enrollData) {
    void startEnrollment();
  } else if (!open) {
    enrollData = null;
    qrDataUrl = "";
    verifyCode = "";
    recoveryCodes = [];
    errorMessage = null;
    step = "qr";
  }
});

async function copyRecoveryCodes() {
  try {
    await navigator.clipboard.writeText(recoveryCodes.join("\n"));
    copiedCodes = true;
    setTimeout(() => (copiedCodes = false), 2000);
    toast.success(m.common_mfa_enroll_copied());
  } catch {
    toast.error(m.auth_ui_copy_failed());
  }
}

async function downloadRecoveryCodes() {
  if (!enrollData) return;
  const content =
    `${m.auth_ui_recovery_codes_title()}\n${m.auth_ui_recovery_codes_generated_on({ date: new Date().toISOString() })}\n\n${m.auth_ui_recovery_codes_keep_safe()}\n${m.auth_ui_recovery_codes_single_use()}\n\n` +
    recoveryCodes.map((c, i) => `${i + 1}. ${c}`).join("\n");

  const { saveExportedFile } = await import("#lib/shared/utils/download");
  await saveExportedFile({
    data: content,
    filename: `orbis-recovery-codes-${Date.now()}.txt`,
    mimeType: "text/plain;charset=utf-8",
    filterName: "Text",
    extensions: ["txt"],
    successMessage: m.common_mfa_enroll_download_txt(),
  });
}

async function handleVerifyAndActivate() {
  if (!enrollData || verifyCode.trim().length < 6 || isSubmitting) return;
  isSubmitting = true;
  errorMessage = null;
  try {
    recoveryCodes = await api.mfaVerifyEnrollment({
      factor_id: enrollData.factor_id,
      code: verifyCode.trim(),
    });
    if (authStore.user) {
      authStore.user = {
        ...authStore.user,
        is_mfa_enabled: true,
      };
      localStorage.setItem("orbis_user", JSON.stringify(authStore.user));
    }
    localStorage.setItem("orbis_mfa_enabled", "true");
    toast.success(m.common_mfa_enroll_success());
    step = "codes";
  } catch (err: unknown) {
    const message =
      err instanceof Error && err.message
        ? err.message
        : m.auth_ui_mfa_verification_failed();
    errorMessage = message;
    toast.error(message);
  } finally {
    isSubmitting = false;
  }
}

function finishEnrollment() {
  open = false;
  onSuccess();
}
</script>

<Dialog bind:open onOpenChange={(val) => !val && onClose?.()}>
  <DialogContent class="sm:max-w-[440px] p-5 font-sans gap-4">
    <!-- Centered Header -->
    <div class="flex flex-col items-center text-center gap-2.5 pt-1">
      <div class="space-y-1">
        <DialogTitle class="text-base font-semibold tracking-tight text-foreground">
          {m.common_mfa_enroll_dialog_title()}
        </DialogTitle>
        <DialogDescription class="text-xs text-muted-foreground leading-relaxed max-w-xs mx-auto">
          {#if step === "verify"}
            {m.common_mfa_enroll_verify_info()}
          {:else if step === "codes"}
            {m.common_mfa_enroll_codes_warning_desc()}
          {:else}
            {m.common_mfa_enroll_qr_step_info()}
          {/if}
        </DialogDescription>
      </div>

      <!-- Subtle Step Progress -->
      <div class="flex items-center gap-1.5 w-28 pt-0.5">
        <div class="flex-1 h-1 rounded-full transition-all {step === 'qr' ? 'bg-primary' : 'bg-primary/40'}"></div>
        <div class="flex-1 h-1 rounded-full transition-all {step === 'verify' ? 'bg-primary' : step === 'codes' ? 'bg-primary/40' : 'bg-muted'}"></div>
        <div class="flex-1 h-1 rounded-full transition-all {step === 'codes' ? 'bg-primary' : 'bg-muted'}"></div>
      </div>
    </div>

    {#if isLoading}
      <div class="py-10 flex flex-col items-center justify-center gap-3 text-muted-foreground">
        <LoadingIndicator size={24} class="h-6 w-6 text-primary" />
        <span class="text-xs">{m.auth_ui_mfa_generating_keys()}</span>
      </div>
    {:else if enrollData}
      {#if step === "qr"}
        <div class="flex flex-col items-center gap-4 text-center">
          <div class="p-2.5 bg-white rounded-md border border-border shadow-xs">
            {#if qrDataUrl}
              <img src={qrDataUrl} alt={m.auth_ui_mfa_qr_alt()} class="w-40 h-40 rounded-sm object-contain" />
            {/if}
          </div>

          <div class="w-full" dir="ltr">
            <CopyableInput
              id="mfa-enroll-secret"
              label={m.common_mfa_enroll_manual_key()}
              value={enrollData.secret}
            />
          </div>

          <div class="flex flex-col gap-2 w-full pt-1">
            <Button
              size="default"
              class="w-full h-10 text-xs font-semibold gap-1.5"
              onclick={() => {
                errorMessage = null;
                step = "verify";
              }}
            >
              <span>{m.common_mfa_enroll_step_verify_btn()}</span>
              <ArrowRight class="w-3.5 h-3.5 rtl:rotate-180" />
            </Button>
            <Button
              variant="ghost"
              size="default"
              class="w-full h-9 text-xs font-medium text-muted-foreground"
              onclick={() => {
                open = false;
                onClose?.();
              }}
            >
              {m.common_titlebar_close()}
            </Button>
          </div>
        </div>

      {:else if step === "verify"}
        <div class="flex flex-col items-center gap-4">
          <div class="py-1">
            <OtpInput
              bind:value={verifyCode}
              autofocus={step === "verify"}
              invalid={Boolean(errorMessage)}
              disabled={isSubmitting}
              onInput={() => {
                errorMessage = null;
              }}
              onComplete={() => {
                void handleVerifyAndActivate();
              }}
              onSubmit={() => {
                void handleVerifyAndActivate();
              }}
            />
          </div>

          {#if errorMessage}
            <div class="w-full rounded-md border border-destructive/25 bg-destructive/10 px-3 py-2 text-center text-xs font-medium text-destructive">
              {errorMessage}
            </div>
          {/if}

          <div class="flex flex-col gap-2 w-full pt-1">
            <Button
              size="default"
              class="w-full h-10 text-xs font-semibold gap-2"
              disabled={verifyCode.length < 6 || isSubmitting}
              onclick={handleVerifyAndActivate}
            >
              {#if isSubmitting}
                <LoadingIndicator size={15} class="h-3.5 w-3.5" />
                <span>{m.common_mfa_enroll_confirm_btn()}</span>
              {:else}
                <UserBadgeCheck class="w-4 h-4" />
                <span>{m.common_mfa_enroll_confirm_btn()}</span>
              {/if}
            </Button>
            <Button
              variant="ghost"
              size="default"
              class="w-full h-9 text-xs font-medium text-muted-foreground"
              disabled={isSubmitting}
              onclick={() => {
                errorMessage = null;
                step = "qr";
              }}
            >
              {m.ui_onboarding_onboarding_footer_back()}
            </Button>
          </div>
        </div>

      {:else if step === "codes"}
        <div class="flex flex-col gap-3.5 text-start">
          <div class="grid grid-cols-2 gap-1.5 p-2.5 bg-muted/30 border border-border rounded-md font-mono text-xs" dir="ltr">
            {#each recoveryCodes as code, index (code)}
              <div class="flex items-center gap-2 py-1.5 px-2.5 rounded-sm bg-background border border-border/50">
                <span class="text-[10px] text-muted-foreground w-3.5">{index + 1}.</span>
                <span class="font-semibold text-foreground tracking-wider">{code}</span>
              </div>
            {/each}
          </div>

          <div class="flex items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              class="flex-1 h-9 gap-1.5 text-xs font-medium"
              onclick={copyRecoveryCodes}
            >
              {#if copiedCodes}
                <Check class="w-3.5 h-3.5 text-emerald-500" />
                <span>{m.common_mfa_enroll_copied()}</span>
              {:else}
                <Clipboard class="w-3.5 h-3.5" />
                <span>{m.common_mfa_enroll_copy_all_codes()}</span>
              {/if}
            </Button>
            <Button
              variant="outline"
              size="sm"
              class="flex-1 h-9 gap-1.5 text-xs font-medium"
              onclick={downloadRecoveryCodes}
            >
              <Download class="w-3.5 h-3.5" />
              <span>{m.common_mfa_enroll_download_txt()}</span>
            </Button>
          </div>

          <Button
            size="default"
            class="w-full h-10 text-xs font-semibold gap-1.5"
            onclick={finishEnrollment}
          >
            <Check class="w-4 h-4" />
            <span>{m.common_mfa_enroll_finish_btn()}</span>
          </Button>
        </div>
      {/if}
    {/if}
  </DialogContent>
</Dialog>
