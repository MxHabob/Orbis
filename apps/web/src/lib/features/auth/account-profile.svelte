<!--
  @component AccountProfile
  User account information, preferences, and avatar management.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { onMount } from "svelte";
import { Button } from "@orbis/ui/button";
import { Skeleton } from "@orbis/ui/skeleton";
import { themeStore, authStore } from "$lib/stores";
import { toast } from "@orbis/ui";
import { getLocale } from "$lib/paraglide/runtime";
import { changeAppLocale } from "$lib/core/i18n";
import { createUpdateUserProfileMutation } from "./queries";

import {
  AccountDetailsCard,
  AccountPreferencesCard,
  AccountAvatarCard,
} from "$lib/features/auth";

let isLoading = $state(true);
const updateProfile = createUpdateUserProfileMutation();
let isSavingDetails = $derived(updateProfile.isPending);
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
  isLoading = false;
}

onMount(() => {
  loadUserAccount();
});

async function handleSaveDetails(e: Event) {
  e.preventDefault();
  if (!authStore.userId) return;
  try {
    const updatedUser = await updateProfile.mutateAsync({
      userId: authStore.userId,
      data: {
        full_name: fullName.trim(),
        full_name_ar: fullNameAr.trim() || null,
        phone: phone.trim() || null,
        national_id: nationalId.trim() || null,
        gender: gender || null,
        birth_date: birthDate || null,
        address: address.trim() || null,
      },
    });

    authStore.user = updatedUser;
    localStorage.setItem("orbis_user", JSON.stringify(updatedUser));
    themeStore.set(selectedTheme);
    toast.success(m.common_account_save_success());
  } catch (e) {
    console.error("Failed to update user details:", e);
    const msg = (e as any)?.message || String(e);
    toast.error(m.common_account_save_error({ error: msg }));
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

<div class="flex flex-col gap-6">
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

      <div class="flex justify-start pb-2">
        <Button
          type="submit"
          class="px-6 font-semibold h-9 text-xs"
          disabled={isSavingDetails}
        >
          {isSavingDetails ? (m.common_state_saving()) : m.settings_action_save_changes()}
        </Button>
      </div>
    </form>

    <AccountAvatarCard
      bind:avatarUrl
      {fullName}
      {userId}
      bind:useGravatar
      {isSavingAvatar}
      onsave={handleSaveAvatar}
    />
  {/if}
</div>
