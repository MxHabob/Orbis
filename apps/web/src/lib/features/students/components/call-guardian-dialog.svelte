<!--
  @component CallGuardianDialog
  Refined, high-speed communication dialog following Orbis S.C.R.A.P.S. design system.
  Features a sender ↔ recipient Avatar connection header, instant recipient & channel switching,
  backend NotificationAdapter dispatch + OS native handlers, and a prominent primary action button.
-->
<script lang="ts">
import { goto } from "$app/navigation";
import {
  api,
  extractErrorMessage,
  queryKeys,
  type GuardianDto,
  type IntegrationDto,
  type UserDto,
} from "$lib/api";
import { l } from "$lib/core/i18n";
import * as m from "$lib/paraglide/messages";
import { localizeHref } from "$lib/paraglide/runtime";
import { Avatar, AvatarFallback, AvatarImage } from "@orbis/ui/avatar";
import { authStore } from "$lib/stores";
import {
  ArrowsRightLeft,
  Bell,
  Camera,
  ChatBubble,
  Check,
  ClipboardCheck,
  Heart,
  Phone,
  UserPlus,
  Users,
} from "@orbis/icons";
import { LoadingIndicator, toast } from "@orbis/ui";
import { Badge } from "@orbis/ui/badge";
import { Button } from "@orbis/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@orbis/ui/dialog";
import { Skeleton } from "@orbis/ui/skeleton";
import { Textarea } from "@orbis/ui/textarea";
import { createQuery } from "@tanstack/svelte-query";
import { isTauri } from "@tauri-apps/api/core";

let {
  open = $bindable(false),
  orgId,
  studentId,
  studentName = "",
  studentPhone = null,
  bloodType = null,
  medicalNotes = null,
  specialNeedsNotes = null,
  doctorPhone = null,
  onAddGuardian,
}: {
  open?: boolean;
  orgId: string;
  studentId: string;
  studentName?: string;
  studentPhone?: string | null;
  bloodType?: string | null;
  medicalNotes?: string | null;
  specialNeedsNotes?: string | null;
  doctorPhone?: string | null;
  onAddGuardian?: () => void;
} = $props();

const relationLabels: Record<string, () => string> = {
  father: m.common_guardians_relationship_father,
  mother: m.common_guardians_relationship_mother,
  sibling: m.common_guardians_relation_sibling,
  grandparent: m.common_guardians_relation_grandparent,
  uncle: m.common_guardians_relation_uncle,
  other: m.common_guardians_relationship_other,
};

const guardiansQuery = createQuery(() => ({
  queryKey: queryKeys.student.guardians(studentId),
  queryFn: async () => {
    const links = await api.listGuardians(studentId);
    const userMap: Record<string, UserDto> = {};
    const iamUserIds: Record<string, string> = {};
    let orgUsersCache: UserDto[] | null = null;

    await Promise.all(
      links.map(async (link) => {
        try {
          const u = await api.getUser(link.guardian_id);
          if (u) {
            userMap[link.guardian_id] = u;
            iamUserIds[link.guardian_id] = u.id;
            return;
          }
        } catch {
          // Fallback to person lookup when guardian_id is a person_id
        }
        try {
          const [p, users] = await Promise.all([
            api.getPerson(link.guardian_id),
            orgUsersCache
              ? Promise.resolve(orgUsersCache)
              : api.listUsers().then((list) => {
                  orgUsersCache = list;
                  return list;
                }),
          ]);
          const matchedUser = users.find(
            (u) => u.person_id === link.guardian_id,
          );
          if (matchedUser) {
            iamUserIds[link.guardian_id] = matchedUser.id;
          }
          if (p) {
            userMap[link.guardian_id] = {
              id: matchedUser?.id ?? p.id,
              person_id: p.id,
              full_name: p.full_name_ar || p.full_name,
              full_name_ar: p.full_name_ar ?? undefined,
              phone: p.phone ?? matchedUser?.phone ?? undefined,
              email: p.email ?? matchedUser?.email ?? "",
              national_id: p.national_id ?? undefined,
            } as UserDto;
          } else if (matchedUser) {
            userMap[link.guardian_id] = matchedUser;
          }
        } catch {
          // Skip unavailable records gracefully
        }
      }),
    );
    return { links, userMap, iamUserIds };
  },
  enabled: open && Boolean(studentId),
  staleTime: 3 * 60 * 1000,
}));

const integrationsQuery = createQuery<IntegrationDto[]>(() => ({
  queryKey: ["integrations", orgId],
  queryFn: () => api.listIntegrations(),
  enabled: open && Boolean(orgId),
  staleTime: 2 * 60 * 1000,
}));

const activeIntegrations = $derived(
  (integrationsQuery.data ?? []).filter((i) => i.is_enabled),
);

const whatsappIntegration = $derived(
  activeIntegrations.find(
    (i) =>
      i.category?.toLowerCase() === "whatsapp" ||
      ["whatsapp", "meta", "twilio_whatsapp"].includes(
        i.provider_name?.toLowerCase(),
      ),
  ),
);

const smsIntegration = $derived(
  activeIntegrations.find(
    (i) =>
      i.category?.toLowerCase() === "sms" ||
      ["twilio", "unifonic", "yamamah", "sms"].includes(
        i.provider_name?.toLowerCase(),
      ),
  ),
);

const emailIntegration = $derived(
  activeIntegrations.find(
    (i) =>
      i.category?.toLowerCase() === "email" ||
      ["smtp", "resend", "sendgrid", "mailgun", "postmark", "email"].includes(
        i.provider_name?.toLowerCase(),
      ),
  ),
);

const meetIntegration = $derived(
  activeIntegrations.find((i) =>
    ["google_meet", "meet", "zoom", "teams", "jitsi", "video"].includes(
      `${i.category || ""} ${i.provider_name || ""}`.toLowerCase(),
    ),
  ),
);

const meetLaunchUrl = $derived.by(() => {
  const raw = meetIntegration as unknown as Record<string, unknown> | undefined;
  const cfg = (raw?.config ?? raw?.settings ?? {}) as Record<string, unknown>;
  const configured =
    (typeof cfg.meeting_url === "string" && cfg.meeting_url) ||
    (typeof cfg.url === "string" && cfg.url) ||
    "";
  if (configured) return configured;
  const provider = `${meetIntegration?.provider_name || ""}`.toLowerCase();
  if (provider.includes("meet")) return "https://meet.google.com/new";
  return "";
});

interface ResolvedGuardian {
  link: GuardianDto;
  user: UserDto | null;
  name: string;
  relation: string;
  phone: string | null;
  email: string | null;
  iamUserId: string | null;
  priorityScore: number;
}

const resolvedGuardians = $derived.by<ResolvedGuardian[]>(() => {
  const data = guardiansQuery.data;
  if (!data) return [];
  const iamMap =
    (data as { iamUserIds?: Record<string, string> }).iamUserIds ?? {};
  return data.links
    .map((link) => {
      const user = data.userMap[link.guardian_id] ?? null;
      const phone = user?.phone?.trim() || null;
      const email = user?.email?.trim() || null;
      const iamUserId =
        iamMap[link.guardian_id] ??
        (user?.id && user.id !== link.guardian_id ? user.id : null);
      const priorityScore =
        (phone ? 100 : 0) +
        (iamUserId ? 40 : 0) +
        (email ? 30 : 0) +
        (link.is_emergency_contact ? 20 : 0) +
        (link.is_primary ? 10 : 0);
      return {
        link,
        user,
        name: user?.full_name || m.common_guardians_tab(),
        relation: relationLabels[link.relationship]?.() ?? link.relationship,
        phone,
        email,
        iamUserId,
        priorityScore,
      };
    })
    .sort((a, b) => b.priorityScore - a.priorityScore);
});

type ChannelId = "call" | "in_app" | "whatsapp" | "sms" | "email" | "meet";

let selectedGuardianId = $state<string | null>(null);
let selectedChannel = $state<ChannelId>("call");
let messageText = $state("");
let wasOpen = $state(false);
let isSubmitting = $state(false);
let copiedPhone = $state<string | null>(null);

const selectedGuardian = $derived(
  resolvedGuardians.find((g) => g.link.id === selectedGuardianId) ??
    resolvedGuardians[0] ??
    null,
);

const activePhone = $derived(
  selectedGuardian?.phone ||
    (!selectedGuardian ? studentPhone?.trim() || null : null),
);

const availableChannels = $derived.by<{ id: ChannelId; label: string }[]>(
  () => {
    const list: { id: ChannelId; label: string }[] = [];
    if (activePhone) {
      list.push({ id: "call", label: m.students_call_dialog_action_call() });
    }
    if (selectedGuardian?.iamUserId) {
      list.push({
        id: "in_app",
        label: m.students_call_dialog_action_notify(),
      });
    }
    if (selectedGuardian?.phone && whatsappIntegration) {
      list.push({
        id: "whatsapp",
        label: m.students_call_dialog_action_whatsapp(),
      });
    }
    if (selectedGuardian?.phone && smsIntegration) {
      list.push({ id: "sms", label: m.students_call_dialog_action_sms() });
    }
    if (selectedGuardian?.email && (emailIntegration || !activePhone)) {
      list.push({ id: "email", label: m.students_call_dialog_action_email() });
    }
    if (meetIntegration && meetLaunchUrl) {
      list.push({ id: "meet", label: m.students_call_dialog_action_meet() });
    }
    return list;
  },
);

$effect(() => {
  if (open && !wasOpen) {
    messageText = m.students_call_dialog_message_default({
      name: studentName || "",
    });
  }
  wasOpen = open;
});

$effect(() => {
  if (resolvedGuardians.length > 0 && !selectedGuardianId) {
    selectedGuardianId = resolvedGuardians[0].link.id;
  }
});

$effect(() => {
  if (
    availableChannels.length > 0 &&
    !availableChannels.some((c) => c.id === selectedChannel)
  ) {
    selectedChannel = availableChannels[0].id;
  }
});

const currentUserName = $derived(
  l(authStore.user?.full_name_ar, authStore.user?.full_name ?? "") ||
    authStore.user?.email ||
    "",
);

const targetName = $derived(
  selectedGuardian?.name || studentName || m.common_guardians_tab(),
);

function getInitials(name: string): string {
  const parts = name.trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) return "?";
  if (parts.length === 1) return parts[0].slice(0, 2).toUpperCase();
  return `${parts[0][0]}${parts[parts.length - 1][0]}`.toUpperCase();
}

const resolvedDoctorPhone = $derived.by(() => {
  if (doctorPhone?.trim()) return doctorPhone.trim();
  const source = [medicalNotes, specialNeedsNotes].filter(Boolean).join(" ");
  const match = source.match(/(?:\+?\d[\d\s-]{6,14}\d)/);
  return match ? match[0].replace(/\s+/g, "") : null;
});

const hasMedicalInfo = $derived(
  Boolean(
    bloodType?.trim() ||
      medicalNotes?.trim() ||
      specialNeedsNotes?.trim() ||
      resolvedDoctorPhone,
  ),
);

function applyPreset(preset: "followup" | "urgent" | "meet") {
  const name = studentName || "";
  if (preset === "urgent") {
    messageText = m.students_call_dialog_preset_urgent_msg({ name });
  } else if (preset === "meet" && meetLaunchUrl) {
    messageText = m.students_call_dialog_preset_meet_msg({
      name,
      link: meetLaunchUrl,
    });
  } else {
    messageText = m.students_call_dialog_message_default({ name });
  }
}

async function launchOsUri(uri: string) {
  try {
    if (isTauri()) {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(uri);
      return;
    }
    if (uri.startsWith("http")) {
      window.open(uri, "_blank", "noopener,noreferrer");
    } else {
      window.location.href = uri;
    }
  } catch (err) {
    toast.error(extractErrorMessage(err));
  }
}

function callNumber(phone: string) {
  const clean = phone.replace(/[^\d+]/g, "");
  void launchOsUri(`tel:${clean}`);
}

async function copyPhone(phone: string) {
  try {
    await navigator.clipboard.writeText(phone);
    copiedPhone = phone;
    toast.success(m.students_call_dialog_copied({ phone }));
    setTimeout(() => {
      if (copiedPhone === phone) copiedPhone = null;
    }, 1800);
  } catch {
    toast.error(m.students_call_dialog_copy_failed());
  }
}

async function executePrimaryAction() {
  if (selectedChannel === "call") {
    if (activePhone) callNumber(activePhone);
    return;
  }
  if (selectedChannel === "meet") {
    if (meetLaunchUrl) {
      applyPreset("meet");
      await launchOsUri(meetLaunchUrl);
    }
    return;
  }

  const body =
    messageText.trim() ||
    m.students_call_dialog_message_default({ name: studentName || "" });
  const subject = `${m.students_detail_call_guardian()}${studentName ? ` - ${studentName}` : ""}`;

  let recipient = "";
  let integrationId: string | undefined;
  let guardianUserId: string | undefined;
  let fallbackUri: string | undefined;

  if (selectedChannel === "in_app") {
    if (!selectedGuardian?.iamUserId) return;
    recipient = selectedGuardian.iamUserId;
    guardianUserId = selectedGuardian.iamUserId;
  } else if (selectedChannel === "whatsapp") {
    if (!selectedGuardian?.phone) return;
    recipient = selectedGuardian.phone;
    integrationId = whatsappIntegration?.id;
    const digits = recipient.replace(/[^\d]/g, "");
    if (digits) {
      fallbackUri = `https://wa.me/${digits}?text=${encodeURIComponent(body)}`;
    }
  } else if (selectedChannel === "sms") {
    if (!selectedGuardian?.phone) return;
    recipient = selectedGuardian.phone;
    integrationId = smsIntegration?.id;
    fallbackUri = `sms:${recipient.replace(/[^\d+]/g, "")}?body=${encodeURIComponent(body)}`;
  } else if (selectedChannel === "email") {
    if (!selectedGuardian?.email) return;
    recipient = selectedGuardian.email;
    integrationId = emailIntegration?.id;
    fallbackUri = `mailto:${recipient}?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`;
    if (!emailIntegration) {
      await launchOsUri(fallbackUri);
      return;
    }
  }

  isSubmitting = true;
  try {
    await api.notifyGuardian(studentId, {
      channel: selectedChannel,
      recipient,
      subject,
      body,
      integration_id: integrationId,
      guardian_user_id: guardianUserId,
    });
    toast.success(
      m.students_call_dialog_notify_sent({
        channel:
          availableChannels.find((c) => c.id === selectedChannel)?.label ??
          selectedChannel,
      }),
    );
    open = false;
  } catch (err) {
    if (fallbackUri) {
      await launchOsUri(fallbackUri);
    } else {
      toast.error(extractErrorMessage(err));
    }
  } finally {
    isSubmitting = false;
  }
}

function handleManageGuardians() {
  open = false;
  if (onAddGuardian) {
    onAddGuardian();
  } else {
    void goto(localizeHref(`/${orgId}/students/${studentId}/guardians`));
  }
}
</script>

<Dialog bind:open>
  <DialogContent class="sm:max-w-md text-start">
    <DialogHeader class="sr-only">
      <DialogTitle>{m.students_detail_call_guardian()}</DialogTitle>
      <DialogDescription>{studentName}</DialogDescription>
    </DialogHeader>

    <!-- Visual Sender <-> Recipient Connection Header -->
    <div class="flex items-center justify-center gap-4 pt-2 pb-1">
      <div class="flex flex-col items-center gap-1.5 w-28 min-w-0">
        <Avatar class="size-24 border border-border">
          {#if authStore.user?.avatar_url}
            <AvatarImage src={String(authStore.user.avatar_url)} alt={currentUserName} />
          {/if}
          <AvatarFallback class="text-2xl font-semibold bg-muted text-foreground">
            {getInitials(currentUserName)}
          </AvatarFallback>
        </Avatar>
        <span class="text-xs font-medium text-foreground truncate max-w-full">
          {currentUserName}
        </span>
      </div>

      <ArrowsRightLeft size={20} class="text-muted-foreground shrink-0 -mt-4" />

      <div class="flex flex-col items-center gap-1.5 w-28 min-w-0">
        <Avatar class="size-24 border border-border">
          {#if selectedGuardian?.user?.avatar_url}
            <AvatarImage src={String(selectedGuardian.user.avatar_url)} alt={targetName} />
          {/if}
          <AvatarFallback class="text-2xl font-semibold bg-muted text-foreground">
            {getInitials(targetName)}
          </AvatarFallback>
        </Avatar>
        <span class="text-xs font-medium text-foreground truncate max-w-full">
          {targetName}
        </span>
        {#if selectedGuardian}
          <span class="text-[10px] text-muted-foreground -mt-1">
            {selectedGuardian.relation}
          </span>
        {/if}
      </div>
    </div>

    <div class="flex flex-col gap-3 py-1">
      {#if guardiansQuery.isLoading}
        <Skeleton class="h-9 w-full rounded-md" />
        <Skeleton class="h-20 w-full rounded-md" />
      {:else if resolvedGuardians.length === 0 && !studentPhone?.trim()}
        <div class="rounded-md border border-border/80 bg-muted/30 p-3 flex items-center justify-between gap-3">
          <span class="text-xs text-muted-foreground">{m.students_call_dialog_no_guardian_title()}</span>
          <Button variant="outline" size="sm" class="h-7 text-xs gap-1.5 shrink-0" onclick={handleManageGuardians}>
            <UserPlus size={13} />
            <span>{m.common_guardians_add()}</span>
          </Button>
        </div>
      {:else}
        <!-- Recipient Switcher (when multiple guardians exist) -->
        {#if resolvedGuardians.length > 1}
          <div class="flex flex-wrap items-center justify-center gap-1.5">
            {#each resolvedGuardians as item (item.link.id)}
              <Button
                type="button"
                size="sm"
                variant={selectedGuardian?.link.id === item.link.id ? "secondary" : "ghost"}
                class="h-7 px-2.5 text-xs gap-1.5 rounded-full"
                onclick={() => (selectedGuardianId = item.link.id)}
              >
                <span>{item.name}</span>
                <span class="text-[10px] text-muted-foreground">({item.relation})</span>
              </Button>
            {/each}
          </div>
        {/if}

        <!-- Channel Selector Pills -->
        {#if availableChannels.length > 1}
          <div class="flex flex-wrap items-center justify-center gap-1.5">
            {#each availableChannels as ch (ch.id)}
              <Button
                type="button"
                size="sm"
                variant={selectedChannel === ch.id ? "default" : "outline"}
                class="h-7 px-2.5 text-xs gap-1.5"
                onclick={() => (selectedChannel = ch.id)}
              >
                {#if ch.id === "call"}
                  <Phone size={12} />
                {:else if ch.id === "in_app"}
                  <Bell size={12} />
                {:else if ch.id === "whatsapp"}
                  <ChatBubble size={12} />
                {:else if ch.id === "meet"}
                  <Camera size={12} />
                {/if}
                <span>{ch.label}</span>
              </Button>
            {/each}
          </div>
        {/if}

        <!-- Active Channel Form Body -->
        {#if selectedChannel === "call" && activePhone}
          <div class="rounded-md border border-border/80 bg-muted/20 px-3 py-2.5 flex items-center justify-between gap-2">
            <span class="text-sm font-mono font-semibold tabular-nums text-foreground" dir="ltr">
              {activePhone}
            </span>
            <Button
              type="button"
              size="icon"
              variant="ghost"
              class="h-7 w-7 text-muted-foreground"
              onclick={() => copyPhone(activePhone)}
              title={m.students_call_dialog_action_copy()}
              aria-label={m.students_call_dialog_action_copy()}
            >
              {#if copiedPhone === activePhone}
                <Check size={14} class="text-emerald-500" />
              {:else}
                <ClipboardCheck size={14} />
              {/if}
            </Button>
          </div>
        {:else if availableChannels.length > 0}
          <div class="flex flex-col gap-1.5">
            <div class="flex flex-wrap items-center gap-1">
              <Button
                type="button"
                variant="ghost"
                size="sm"
                class="h-6 px-2 text-[10px] text-muted-foreground hover:text-foreground"
                onclick={() => applyPreset("followup")}
              >
                {m.students_call_dialog_preset_followup()}
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                class="h-6 px-2 text-[10px] text-muted-foreground hover:text-foreground"
                onclick={() => applyPreset("urgent")}
              >
                {m.students_call_dialog_preset_urgent()}
              </Button>
              {#if meetIntegration && meetLaunchUrl}
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  class="h-6 px-2 text-[10px] text-muted-foreground hover:text-foreground gap-1"
                  onclick={() => applyPreset("meet")}
                >
                  <Camera size={11} />
                  <span>{m.students_call_dialog_preset_meet()}</span>
                </Button>
              {/if}
            </div>
            <Textarea
              bind:value={messageText}
              rows={3}
              class="text-xs bg-background resize-none"
            />
          </div>
        {/if}
      {/if}

      <!-- Medical Info & Doctor Phone (only when present) -->
      {#if hasMedicalInfo}
        <div class="rounded-md border border-border/80 bg-card px-3 py-2 flex flex-col gap-1.5 text-xs">
          <div class="flex items-center justify-between gap-2 flex-wrap">
            <div class="flex items-center gap-1.5 text-muted-foreground">
              <Heart size={13} class="text-primary shrink-0" />
              {#if bloodType?.trim()}
                <Badge variant="outline" class="font-mono text-[11px] font-semibold">{bloodType}</Badge>
              {/if}
            </div>
            {#if resolvedDoctorPhone}
              <Button
                type="button"
                size="sm"
                variant="outline"
                class="h-7 text-xs gap-1.5 font-mono"
                onclick={() => callNumber(resolvedDoctorPhone)}
              >
                <Phone size={12} />
                <span>{m.students_call_dialog_call_doctor()}</span>
              </Button>
            {/if}
          </div>

          {#if medicalNotes?.trim()}
            <p class="text-xs text-foreground leading-relaxed">{medicalNotes}</p>
          {/if}

          {#if specialNeedsNotes?.trim()}
            <p class="text-[11px] text-muted-foreground leading-relaxed">{specialNeedsNotes}</p>
          {/if}
        </div>
      {/if}
    </div>

    <!-- Large Primary Action + Secondary Footer -->
    <DialogFooter class="flex-col sm:flex-col gap-2 pt-1">
      {#if availableChannels.length > 0}
        {@const activeLabel =
          availableChannels.find((c) => c.id === selectedChannel)?.label ??
          m.students_detail_call_guardian()}
        <Button
          type="button"
          size="lg"
          class="w-full h-10 text-xs font-semibold gap-2"
          disabled={isSubmitting}
          onclick={executePrimaryAction}
        >
          {#if isSubmitting}
            <LoadingIndicator size={14} />
          {:else if selectedChannel === "call"}
            <Phone size={14} />
          {:else if selectedChannel === "in_app"}
            <Bell size={14} />
          {:else if selectedChannel === "whatsapp"}
            <ChatBubble size={14} />
          {:else if selectedChannel === "meet"}
            <Camera size={14} />
          {/if}
          <span>{activeLabel}</span>
        </Button>
      {/if}

      <div class="flex items-center justify-between w-full">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          class="text-xs h-8 gap-1.5 text-muted-foreground"
          onclick={handleManageGuardians}
        >
          <Users size={13} />
          <span>{m.students_call_dialog_manage_guardians()}</span>
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          class="text-xs h-8 text-muted-foreground"
          onclick={() => (open = false)}
        >
          {m.common_action_cancel()}
        </Button>
      </div>
    </DialogFooter>
  </DialogContent>
</Dialog>
