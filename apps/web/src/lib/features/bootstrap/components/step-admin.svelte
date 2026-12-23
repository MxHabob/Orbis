<!--
  @component StepAdmin
  Step 4: Create the initial primary administrator account.
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import type { OnboardingFormModel } from "../types";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Button } from "@orbis/ui/button";
import UserAvatar from "#lib/shared/components/user-avatar.svelte";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Card, CardContent } from "@orbis/ui/card";
import { Eye, EyeSlash } from "@orbis/icons";
import PhoneInput from "#lib/shared/components/phone-input.svelte";
import { suggestLocalTranslation } from "#lib/shared/translation/local-engine";

let {
  form = $bindable<OnboardingFormModel>(),
  errors = {},
}: {
  form: OnboardingFormModel;
  errors?: Record<string, string>;
} = $props();

function joinNameParts(first: string, last: string): string {
  const f = first.trim();
  const l = last.trim();
  if (!f && !l) return "";
  if (f && l && f === l) return f;
  return [f, l].filter(Boolean).join(" ");
}

function splitFullName(full: string): [string, string] {
  const parts = full.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return ["", ""];
  if (parts.length === 1) return [parts[0]!, parts[0]!];
  return [parts[0]!, parts.slice(1).join(" ")];
}

let fullNameAr = $state(
  joinNameParts(form.adminFirstNameAr, form.adminLastNameAr),
);
let fullNameEn = $state(joinNameParts(form.adminFirstName, form.adminLastName));
let showPassword = $state(false);
let showConfirmPassword = $state(false);

$effect(() => {
  const [firstAr, lastAr] = splitFullName(fullNameAr);
  if (form.adminFirstNameAr !== firstAr) form.adminFirstNameAr = firstAr;
  if (form.adminLastNameAr !== lastAr) form.adminLastNameAr = lastAr;
});

$effect(() => {
  const [firstEn, lastEn] = splitFullName(fullNameEn);
  if (form.adminFirstName !== firstEn) form.adminFirstName = firstEn;
  if (form.adminLastName !== lastEn) form.adminLastName = lastEn;
});

const displayAdminName = $derived(
  fullNameAr.trim() ||
    fullNameEn.trim() ||
    m.ui_onboarding_admin_administrator(),
);

const passwordStrength = $derived.by(() => {
  const pwd = form.adminPassword || "";
  let score = 0;
  if (pwd.length >= 8) score++;
  if (pwd.length >= 12) score++;
  if (/[A-Z]/.test(pwd)) score++;
  if (/[0-9]/.test(pwd)) score++;
  if (/[^A-Za-z0-9]/.test(pwd)) score++;
  return score;
});

const strengthLabel = $derived.by(() => {
  if (!form.adminPassword) return { text: "", color: "bg-muted", width: "0%" };
  if (passwordStrength <= 2)
    return {
      text: m.ui_onboarding_admin_weak(),
      color: "bg-destructive",
      width: "30%",
    };
  if (passwordStrength <= 3)
    return {
      text: m.ui_onboarding_admin_fair(),
      color: "bg-amber-500",
      width: "60%",
    };
  if (passwordStrength <= 4)
    return {
      text: m.ui_onboarding_admin_good(),
      color: "bg-blue-500",
      width: "80%",
    };
  return {
    text: m.ui_onboarding_admin_strong(),
    color: "bg-emerald-500",
    width: "100%",
  };
});
</script>

<section class="w-full py-2 text-start">
  <Card class="rounded-md border-border">
    <CardContent class="space-y-6 p-5 sm:p-6">
      <div class="flex items-center gap-3 border-b border-border pb-4">
        <UserAvatar
          name={displayAdminName}
          size="sm"
          class="size-10 shrink-0"
        />
        <div class="min-w-0">
          <p class="truncate text-sm font-semibold text-foreground">
            {displayAdminName}
          </p>
          {#if form.adminEmail.trim()}
            <p class="truncate text-xs text-muted-foreground font-mono">
              {form.adminEmail.trim()}
            </p>
          {/if}
        </div>
      </div>

      <BilingualNameFields
        arId="admin-full-name-ar"
        enId="admin-full-name-en"
        arLabel={m.ui_copy_full_name_ar_9214cac5()}
        enLabel={m.ui_copy_full_name_en_84cacaf7()}
        enRequired
        bind:arValue={fullNameAr}
        bind:enValue={fullNameEn}
        arPlaceholder={m.settings_ui_user_name_arabic_example()}
        enPlaceholder={m.settings_ui_user_name_english_example()}
        enError={errors.adminFirstName || errors.adminLastName}
        kind="person-name"
        requestSuggestion={suggestLocalTranslation}
        replaceUneditedInitialValues
        loadingMessage={m.bilingual_entry_loading()}
        failureMessage={m.bilingual_entry_failure()}
      />

      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
        <div class="space-y-1.5">
          <Label for="admin-email" class="text-xs font-medium text-foreground">
            {m.ui_onboarding_admin_primary_email_address()}
            <span class="text-destructive" aria-hidden="true"> *</span>
          </Label>
          <Input
            id="admin-email"
            type="email"
            placeholder={m.settings_ui_email_example()}
            bind:value={form.adminEmail}
            required
            aria-invalid={errors.adminEmail ? "true" : undefined}
            aria-describedby={errors.adminEmail ? "admin-email-error" : undefined}
            class="h-9 text-xs"
          />
          {#if errors.adminEmail}
            <p id="admin-email-error" class="text-xs text-destructive" role="alert">
              {errors.adminEmail}
            </p>
          {/if}
        </div>

        <div class="space-y-1.5">
          <Label for="admin-phone" class="text-xs font-medium text-foreground">
            {m.setup_bootstrap_admin_phone_optional()}
          </Label>
          <PhoneInput
            id="admin-phone"
            bind:value={form.adminPhone}
            preferredCountry={form.countryCode}
          />
        </div>
      </div>

      <div class="grid grid-cols-1 gap-4 border-t border-border pt-5 sm:grid-cols-2">
        <div class="space-y-1.5">
          <Label for="admin-pwd" class="text-xs font-medium text-foreground">
            {m.ui_onboarding_admin_password()}
            <span class="text-destructive" aria-hidden="true"> *</span>
          </Label>
          <div class="flex items-center gap-2">
            <Input
              id="admin-pwd"
              type={showPassword ? "text" : "password"}
              placeholder="••••••••••••"
              bind:value={form.adminPassword}
              required
              aria-invalid={errors.adminPassword ? "true" : undefined}
              aria-describedby={errors.adminPassword ? "admin-pwd-error" : undefined}
              autocomplete="new-password"
              class="h-9 flex-1 text-xs font-mono"
            />
            <Button
              type="button"
              variant="outline"
              size="icon"
              tabindex={-1}
              class="h-9 w-9 shrink-0 cursor-pointer rounded-md border-input text-muted-foreground hover:text-foreground"
              onclick={() => (showPassword = !showPassword)}
              aria-label={showPassword ? m.auth_login_hide_password() : m.auth_login_show_password()}
            >
              {#if showPassword}
                <EyeSlash size={15} strokeWidth={2} />
              {:else}
                <Eye size={15} strokeWidth={2} />
              {/if}
            </Button>
          </div>
          {#if errors.adminPassword}
            <p id="admin-pwd-error" class="text-xs text-destructive" role="alert">
              {errors.adminPassword}
            </p>
          {/if}

          {#if form.adminPassword}
            <div class="space-y-1 pt-1">
              <div
                class="h-1.5 w-full overflow-hidden rounded-full bg-muted"
                role="meter"
                aria-label={m.ui_onboarding_admin_strength()}
                aria-valuemin={0}
                aria-valuemax={5}
                aria-valuenow={passwordStrength}
              >
                <div
                  class="h-full {strengthLabel.color} transition-all duration-300"
                  style="width: {strengthLabel.width};"
                ></div>
              </div>
              <div class="flex items-center justify-between text-[11px] text-muted-foreground">
                <span>{m.ui_onboarding_admin_strength()}</span>
                <span class="font-medium text-foreground">{strengthLabel.text}</span>
              </div>
            </div>
          {/if}
        </div>

        <div class="space-y-1.5">
          <Label for="admin-pwd-confirm" class="text-xs font-medium text-foreground">
            {m.ui_onboarding_admin_confirm_password()}
            <span class="text-destructive" aria-hidden="true"> *</span>
          </Label>
          <div class="flex items-center gap-2">
            <Input
              id="admin-pwd-confirm"
              type={showConfirmPassword ? "text" : "password"}
              placeholder="••••••••••••"
              bind:value={form.adminConfirmPassword}
              required
              aria-invalid={errors.adminConfirmPassword ? "true" : undefined}
              aria-describedby={errors.adminConfirmPassword ? "admin-pwd-confirm-error" : undefined}
              autocomplete="new-password"
              class="h-9 flex-1 text-xs font-mono"
            />
            <Button
              type="button"
              variant="outline"
              size="icon"
              tabindex={-1}
              class="h-9 w-9 shrink-0 cursor-pointer rounded-md border-input text-muted-foreground hover:text-foreground"
              onclick={() => (showConfirmPassword = !showConfirmPassword)}
              aria-label={showConfirmPassword ? m.auth_login_hide_password() : m.auth_login_show_password()}
            >
              {#if showConfirmPassword}
                <EyeSlash size={15} strokeWidth={2} />
              {:else}
                <Eye size={15} strokeWidth={2} />
              {/if}
            </Button>
          </div>
          {#if errors.adminConfirmPassword}
            <p id="admin-pwd-confirm-error" class="text-xs text-destructive" role="alert">
              {errors.adminConfirmPassword}
            </p>
          {/if}
        </div>
      </div>
    </CardContent>
  </Card>
</section>
