<!--
  @component AccountProfile
  User account information, preferences, and avatar management.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import { Skeleton } from "@orbis/ui/skeleton";
import SettingsBottomBar from "$lib/shared/components/settings-bottom-bar.svelte";
import { themeStore, authStore } from "$lib/stores";
import { toast } from "@orbis/ui";
import { getLocale } from "$lib/paraglide/runtime";
import { changeAppLocale } from "$lib/core/i18n";
import { z } from "zod";
import { FormController } from "$lib/shared/forms/form-controller.svelte";
import { createUpdateUserProfileMutation } from "./queries";

import {
  AccountDetailsCard,
  AccountPreferencesCard,
  AccountAvatarCard,
} from "$lib/features/auth";

const accountProfileSchema = z.object({
  fullName: z.string().trim().min(1),
  fullNameAr: z.string().trim(),
  phone: z.string().trim(),
  nationalId: z.string().trim(),
  gender: z.string(),
  birthDate: z.string(),
  address: z.string().trim(),
});

type AccountDetailsSnapshot = z.infer<typeof accountProfileSchema>;

const accountForm = new FormController<
  AccountDetailsSnapshot,
  AccountDetailsSnapshot
>({
  initialValues: {
    fullName: "",
    fullNameAr: "",
    phone: "",
    nationalId: "",
    gender: "",
    birthDate: "",
    address: "",
  } satisfies AccountDetailsSnapshot,
  schema: accountProfileSchema,
});

let isLoading = $state(true);
const updateProfile = createUpdateUserProfileMutation();
let isSavingDetails = $derived(
  updateProfile.isPending || accountForm.isSubmitting,
);
let isSavingAvatar = $state(false);

let fullName = $state("");
let fullNameAr = $state("");
let phone = $state("");
let nationalId = $state("");
let gender = $state("");
let birthDate = $state("");
let address = $state("");
let email = $derived(authStore.user?.email ?? "");
let userId = $derived(authStore.user?.id ?? "");

let selectedTheme = $state<"light" | "dark" | "system">("system");
let selectedLanguage = $state("ar");

let avatarUrl = $state<string | null>(null);
let useGravatar = $state(false);
let gravatarUrl = $state("");

let initialValues = $state<AccountDetailsSnapshot | null>(null);

function captureSnapshot(): AccountDetailsSnapshot {
  return {
    fullName,
    fullNameAr,
    phone,
    nationalId,
    gender,
    birthDate,
    address,
  };
}

const isDirty = $derived.by(() => {
  if (!initialValues) return false;
  return (
    fullName !== initialValues.fullName ||
    fullNameAr !== initialValues.fullNameAr ||
    phone !== initialValues.phone ||
    nationalId !== initialValues.nationalId ||
    gender !== initialValues.gender ||
    birthDate !== initialValues.birthDate ||
    address !== initialValues.address
  );
});

function handleReset() {
  if (!initialValues) return;
  fullName = initialValues.fullName;
  fullNameAr = initialValues.fullNameAr;
  phone = initialValues.phone;
  nationalId = initialValues.nationalId;
  gender = initialValues.gender;
  birthDate = initialValues.birthDate;
  address = initialValues.address;
  accountForm.reset();
}

async function getGravatarUrl(emailAddress: string) {
  const cleanEmail = emailAddress.trim().toLowerCase();
  const msgBuffer = new TextEncoder().encode(cleanEmail);
  const hashBuffer = await crypto.subtle.digest("SHA-256", msgBuffer);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  const hashHex = hashArray
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
  return `https://gravatar.com/avatar/${hashHex}?d=identicon&s=120`;
}

async function handleLanguageChange(newLocale: string) {
  const lang = newLocale.split("-")[0]?.toLowerCase() || "ar";
  const targetLang = lang === "ar" ? "ar" : "en";
  selectedLanguage = newLocale;

  if (targetLang === getLocale()) return;
  await changeAppLocale(targetLang);
}

function handleThemeChange(theme: "light" | "dark" | "system") {
  selectedTheme = theme;
  themeStore.set(theme);
}

async function loadUserAccount() {
  isLoading = true;
  if (authStore.user) {
    fullName = authStore.user.full_name || "";
    fullNameAr = authStore.user.full_name_ar || "";
    phone = authStore.user.phone || "";
    nationalId = authStore.user.national_id || "";
    gender = authStore.user.gender || "";
    birthDate = authStore.user.birth_date || "";
    address = authStore.user.address || "";
    selectedTheme = themeStore.current;
    selectedLanguage = getLocale();
    const avatar = authStore.user.avatar_url || null;
    avatarUrl = avatar;
    if (avatar && avatar.includes("gravatar.com")) {
      useGravatar = true;
    }
  }
  if (email) {
    try {
      gravatarUrl = await getGravatarUrl(email);
      if (useGravatar && gravatarUrl) {
        avatarUrl = gravatarUrl;
      }
    } catch {
      // Ignore gravatar error
    }
  }
  initialValues = captureSnapshot();
  accountForm.reset();
  isLoading = false;
}

onMount(() => {
  loadUserAccount();
});

async function handleSaveDetails(e?: Event) {
  e?.preventDefault();
  if (!authStore.userId) return;
  accountForm.values = captureSnapshot();
  const submitted = await accountForm.submit(async (result) => {
    const updatedUser = await updateProfile.mutateAsync({
      userId: authStore.userId!,
      data: {
        full_name: result.fullName.trim(),
        full_name_ar: result.fullNameAr.trim() || null,
        phone: result.phone.trim() || null,
        national_id: result.nationalId.trim() || null,
        gender: result.gender || null,
        birth_date: result.birthDate || null,
        address: result.address.trim() || null,
      },
    });

    authStore.user = updatedUser;
    localStorage.setItem("orbis_user", JSON.stringify(updatedUser));
    fullName = updatedUser.full_name || "";
    fullNameAr = updatedUser.full_name_ar || "";
    phone = updatedUser.phone || "";
    nationalId = updatedUser.national_id || "";
    gender = updatedUser.gender || "";
    birthDate = updatedUser.birth_date || "";
    address = updatedUser.address || "";
    themeStore.set(selectedTheme);
    initialValues = captureSnapshot();
    accountForm.reset();
    toast.success(m.common_account_save_success());
  });

  if (!submitted) {
    const msg = accountForm.formError || accountForm.firstError;
    if (msg) {
      toast.error(m.common_account_save_error({ error: msg }));
    }
  }
}

async function handleSaveAvatar(e: Event) {
  e.preventDefault();
  if (!authStore.userId) return;
  isSavingAvatar = true;
  try {
    if (authStore.user) {
      const updatedUser = {
        ...authStore.user,
        avatar: avatarUrl,
      };
      authStore.user = updatedUser as any;
      localStorage.setItem("orbis_user", JSON.stringify(updatedUser));
    }

    toast.success(m.settings_general_avatar_save());
  } catch (e) {
    console.error("Failed to update avatar:", e);
    const msg = (e as any)?.message || String(e);
    toast.error(msg);
  } finally {
    isSavingAvatar = false;
  }
}
</script>

<div class="flex flex-col gap-6 pb-16">
  {#if isLoading}
    <div class="border border-border rounded-md overflow-hidden flex flex-col bg-card" aria-busy="true">
      <div class="bg-muted/20 px-6 py-4 border-b border-border">
        <Skeleton class="h-4 w-28" />
      </div>
      <div class="p-6 flex flex-col gap-4">
        <Skeleton class="h-9 w-full" />
        <Skeleton class="h-9 w-full" />
      </div>
    </div>
  {:else}
    <form onsubmit={handleSaveDetails} class="flex flex-col gap-6">
      <AccountDetailsCard
        bind:fullName
        bind:fullNameAr
        {email}
        bind:phone
        bind:nationalId
        bind:gender
        bind:birthDate
        bind:address
        {userId}
        {isSavingDetails}
      />

      <AccountPreferencesCard
        bind:selectedTheme
        bind:selectedLanguage
        {isSavingDetails}
        onThemeChange={handleThemeChange}
        onLanguageChange={handleLanguageChange}
      />
    </form>

    <AccountAvatarCard
      bind:avatarUrl
      {fullName}
      {userId}
      bind:useGravatar
      {isSavingAvatar}
      onsave={handleSaveAvatar}
    />

    <SettingsBottomBar
      visible={isDirty}
      isSaving={isSavingDetails}
      {isDirty}
      onsave={handleSaveDetails}
      onreset={handleReset}
    />
  {/if}
</div>
