<!-- Margins standardized per UI fix (2026-11-30) -->
<!--
  @component CreateUserSheet
  Enterprise IAM User Provisioning Sheet.
  Adheres strictly to the canonical Orbis Sheet structure (matching DiscountTemplateSheet / Form):
  - Accordion-based multi-section layout
  - FormField wrapper with typed validation & snippets
  - Integrations-driven dynamic delivery channel detection
  - Zero duplicate Person records (reusing authoritative employee, student & guardian person_id)
-->
<script lang="ts">
import { LoadingIndicator } from "@orbis/ui";
import * as m from "$lib/paraglide/messages";
import PhoneInput from "$lib/shared/components/phone-input.svelte";
import { l } from "$lib/core/i18n";
import {
  api,
  queryKeys,
  type ProvisionUserRequest,
  type AccountProvisioningResultDto,
  type EmployeeDetailDto,
  type StudentDetailDto,
  type GuardianDto,
  type IntegrationDto,
} from "$lib/api";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Badge } from "@orbis/ui/badge";
import { FormField } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import * as Sheet from "@orbis/ui/sheet";
import { toast } from "@orbis/ui";
import { Eye, EyeSlash } from "@orbis/icons";
import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import { createEmployeesQuery } from "$lib/features/employees/queries";
import { createStudentsQuery } from "$lib/features/students/queries";
import { GroupSelector } from "$lib/features/groups";
import RoleSelect from "$lib/shared/components/role-select.svelte";
import SearchableSelect from "$lib/shared/components/searchable-select.svelte";
import { authStore } from "$lib/stores/auth.svelte";
import { uiStore } from "$lib/stores/ui.svelte";

interface Props {
  open?: boolean;
  orgId: string;
  onsuccess?: (result: AccountProvisioningResultDto, userName: string) => void;
}

let { open = $bindable(false), orgId, onsuccess }: Props = $props();

const queryClient = useQueryClient();

// ── Persona & Entity State ───────────────────────────────────────────
type PersonaType = "employee" | "student" | "guardian" | "custom";
const preferenceScope = () => ({
  userId: authStore.userId,
  organizationId: orgId,
});
function isPersonaType(value: unknown): value is PersonaType {
  return (
    value === "employee" ||
    value === "student" ||
    value === "guardian" ||
    value === "custom"
  );
}
let personaType = $state<PersonaType>(
  uiStore.getPreference(
    preferenceScope(),
    "users.personaType",
    "employee",
    isPersonaType,
  ),
);

let selectedEmployeeId = $state<string | null>(null);
let selectedStudentId = $state<string | null>(null);

// Guardian Linkage State
let selectedGuardianStudentId = $state<string | null>(null);
let selectedGuardianPersonId = $state<string | null>(null);
let guardianList = $state<GuardianDto[]>([]);
let isLoadingGuardians = $state(false);

// ── Account & Identity Fields ────────────────────────────────────────
let fullName = $state("");
let fullNameAr = $state("");
let email = $state("");
let phone = $state("");
let username = $state("");
let selectedRole = $state("staff");
let selectedGroupIds = $state<string[]>([]);

// ── Password & Security ──────────────────────────────────────────────
type PasswordMode = "auto" | "custom";
let passwordMode = $state<PasswordMode>("auto");
let customPassword = $state("");
let confirmPassword = $state("");
let showPassword = $state(false);

// ── Delivery Channel ─────────────────────────────────────────────────
let deliveryChannel = $state<string>("manual");
let isSubmitting = $state(false);
let showGroupsSection = $state(false);

// ── TanStack Queries ─────────────────────────────────────────────────
const employeesQuery = createEmployeesQuery(
  () => orgId,
  () => ({ page_size: 300 }),
);
const studentsQuery = createStudentsQuery(
  () => orgId,
  () => ({ pageSize: 300 }),
);

// Dynamic Integrations Query (determines active SMS, WhatsApp, Email gateways)
const integrationsQuery = createQuery<IntegrationDto[]>(() => ({
  queryKey: ["integrations", orgId],
  queryFn: () => api.listIntegrations(),
  enabled: !!orgId,
  staleTime: 60 * 1000,
}));

const rawEmployees = $derived<EmployeeDetailDto[]>(
  employeesQuery.data?.items ?? [],
);
const rawStudents = $derived<StudentDetailDto[]>(
  studentsQuery.data?.items ?? [],
);
const integrations = $derived<IntegrationDto[]>(integrationsQuery.data ?? []);

// Dynamic Gateway Capabilities
const hasEmailIntegration = $derived(
  integrations.some(
    (i) =>
      i.is_enabled &&
      (i.category?.toLowerCase() === "email" ||
        ["smtp", "resend", "sendgrid", "mailgun", "postmark", "email"].includes(
          i.provider_name?.toLowerCase(),
        )),
  ),
);

const hasSmsIntegration = $derived(
  integrations.some(
    (i) =>
      i.is_enabled &&
      (i.category?.toLowerCase() === "sms" ||
        ["twilio", "unifonic", "yamamah", "sms"].includes(
          i.provider_name?.toLowerCase(),
        )),
  ),
);

const hasWhatsAppIntegration = $derived(
  integrations.some(
    (i) =>
      i.is_enabled &&
      (i.category?.toLowerCase() === "whatsapp" ||
        ["whatsapp", "meta", "twilio_whatsapp"].includes(
          i.provider_name?.toLowerCase(),
        )),
  ),
);

// Dynamic Available Delivery Channels
interface DeliveryOption {
  id: string;
  name: string;
  desc: string;
  icon: string;
  isAvailable: boolean;
  requiresIntegration?: string;
  badge?: string;
}

const availableChannels = $derived<DeliveryOption[]>([
  {
    id: "manual",
    name: m.settings_ui_delivery_manual_name(),
    desc: m.settings_ui_delivery_manual_description(),
    icon: "📋",
    isAvailable: true,
    badge: m.settings_ui_always_available(),
  },
  {
    id: "email",
    name: m.settings_ui_delivery_email_name(),
    desc: email
      ? m.settings_ui_delivery_send_to({ destination: email })
      : m.settings_ui_delivery_email_description(),
    icon: "✉️",
    isAvailable: hasEmailIntegration,
    requiresIntegration: "SMTP / Email Gateway",
    badge: hasEmailIntegration
      ? m.settings_ui_integration_connected()
      : m.settings_ui_email_integration_required(),
  },
  {
    id: "sms",
    name: m.settings_ui_delivery_sms_name(),
    desc: phone
      ? m.settings_ui_delivery_send_to({ destination: phone })
      : m.settings_ui_delivery_sms_description(),
    icon: "💬",
    isAvailable: hasSmsIntegration,
    requiresIntegration: "SMS Gateway (Twilio / Unifonic)",
    badge: hasSmsIntegration
      ? m.settings_ui_integration_connected()
      : m.settings_ui_sms_gateway_required(),
  },
  {
    id: "whatsapp",
    name: m.settings_ui_delivery_whatsapp_name(),
    desc: phone
      ? m.settings_ui_delivery_send_to({ destination: phone })
      : m.settings_ui_delivery_whatsapp_description(),
    icon: "📱",
    isAvailable: hasWhatsAppIntegration,
    requiresIntegration: "Meta / WhatsApp Business API",
    badge: hasWhatsAppIntegration
      ? m.settings_ui_integration_connected()
      : m.settings_ui_whatsapp_integration_required(),
  },
]);

// Entity lookups
const unprovisionedEmployees = $derived(rawEmployees.filter((e) => !e.user_id));
const unprovisionedStudents = $derived(
  rawStudents.filter((s) => !s.student?.user_id),
);

const currentEmployee = $derived(
  rawEmployees.find((e) => e.id === selectedEmployeeId) ?? null,
);
const currentStudent = $derived(
  rawStudents.find((s) => s.student?.id === selectedStudentId) ?? null,
);
const currentGuardianStudent = $derived(
  rawStudents.find((s) => s.student?.id === selectedGuardianStudentId) ?? null,
);

// ── Helper: Username Generation ──────────────────────────────────────
function cleanUsernameSegment(str: string): string {
  return str
    .trim()
    .toLowerCase()
    .replace(/[^\w\s-]/g, "")
    .replace(/\s+/g, ".")
    .replace(/_{2,}/g, "_")
    .replace(/\.{2,}/g, ".");
}

function generateSuggestedUsername() {
  if (personaType === "employee" && currentEmployee) {
    const fn = currentEmployee.first_name
      ? cleanUsernameSegment(currentEmployee.first_name)
      : "";
    const ln = currentEmployee.last_name
      ? cleanUsernameSegment(currentEmployee.last_name)
      : "";
    const num = currentEmployee.employee_number
      ? cleanUsernameSegment(currentEmployee.employee_number)
      : "";
    if (fn && ln) {
      username = `${fn}.${ln}`;
    } else if (fn && num) {
      username = `${fn}.${num}`;
    } else if (num) {
      username = `emp.${num}`;
    }
  } else if (personaType === "student" && currentStudent) {
    const fn = currentStudent.person?.first_name
      ? cleanUsernameSegment(currentStudent.person.first_name)
      : "";
    const num = currentStudent.student?.student_number
      ? cleanUsernameSegment(currentStudent.student.student_number)
      : "";
    if (fn && num) {
      username = `${fn}.${num}`;
    } else if (num) {
      username = `std.${num}`;
    } else if (fn) {
      username = `std.${fn}`;
    }
  } else if (personaType === "guardian" && fullName) {
    const seg = cleanUsernameSegment(fullName);
    if (seg) username = `p.${seg}`;
  } else if (fullName) {
    const seg = cleanUsernameSegment(fullName);
    if (seg) username = seg;
  }
}

// Reset form
function resetForm() {
  selectedEmployeeId = null;
  selectedStudentId = null;
  selectedGuardianStudentId = null;
  selectedGuardianPersonId = null;
  guardianList = [];
  isLoadingGuardians = false;
  fullName = "";
  fullNameAr = "";
  email = "";
  phone = "";
  username = "";
  customPassword = "";
  confirmPassword = "";
  passwordMode = "auto";
  deliveryChannel = "manual";
  selectedGroupIds = [];
  isSubmitting = false;
  showGroupsSection = false;
}

$effect(() => {
  if (!open) {
    resetForm();
  }
});

function handlePersonaChange(type: PersonaType) {
  personaType = type;
  resetForm();

  if (type === "employee") {
    selectedRole = "staff";
  } else if (type === "student") {
    selectedRole = "student";
  } else if (type === "guardian") {
    selectedRole = "parent";
  } else {
    selectedRole = "staff";
  }
}

function handleSelectEmployee(empId: string | null) {
  selectedEmployeeId = empId;
  const emp = rawEmployees.find((e) => e.id === empId);
  if (!emp) return;

  fullName = `${emp.first_name || ""} ${emp.last_name || ""}`.trim();
  fullNameAr = `${emp.first_name_ar || ""} ${emp.last_name_ar || ""}`.trim();
  email = emp.email || "";
  phone = emp.phone || "";
  selectedRole = emp.employee_type === "teacher" ? "teacher" : "staff";
  generateSuggestedUsername();
}

function handleSelectStudent(stdId: string | null) {
  selectedStudentId = stdId;
  const std = rawStudents.find((s) => s.student?.id === stdId);
  if (!std) return;

  fullName =
    `${std.person?.first_name || ""} ${std.person?.last_name || ""}`.trim();
  fullNameAr =
    `${std.person?.first_name_ar || ""} ${std.person?.last_name_ar || ""}`.trim();
  email = std.person?.email || "";
  phone = std.person?.phone || "";
  selectedRole = "student";
  generateSuggestedUsername();
}

async function handleSelectGuardianStudent(stdId: string | null) {
  selectedGuardianStudentId = stdId;
  selectedGuardianPersonId = null;
  guardianList = [];
  if (!stdId) return;

  isLoadingGuardians = true;
  try {
    const list = await api.listGuardians(stdId);
    guardianList = list ?? [];
  } catch (err) {
    console.error("Failed to fetch student guardians:", err);
    guardianList = [];
  } finally {
    isLoadingGuardians = false;
  }
}

function handleSelectGuardianRecord(g: GuardianDto) {
  selectedGuardianPersonId = g.guardian_id;
  const rel =
    l(g.relationship_ar, g.relationship) || g.relationship || "Guardian";
  const stdName = currentGuardianStudent
    ? l(
        `${currentGuardianStudent.person?.first_name_ar || ""} ${currentGuardianStudent.person?.last_name_ar || ""}`.trim(),
        `${currentGuardianStudent.person?.first_name || ""} ${currentGuardianStudent.person?.last_name || ""}`.trim(),
      )
    : "";
  fullName = `${rel} - ${stdName}`.trim();
  fullNameAr = `${g.relationship_ar || rel} - ${stdName}`.trim();
  phone = g.work_phone || "";
  selectedRole = "parent";
  generateSuggestedUsername();
}

// ── Submit Provisioning ──────────────────────────────────────────────
async function handleSubmit() {
  const finalUsername = username.trim().toLowerCase();
  if (!finalUsername) {
    toast.error(m.ui_copy_please_enter_a_valid_username_5bef8f34());
    return;
  }

  if (finalUsername.length < 3) {
    toast.error(m.settings_ui_username_min_length_error());
    return;
  }

  if (!selectedRole) {
    toast.error(m.ui_copy_please_select_a_user_role_e59e6c02());
    return;
  }

  if (passwordMode === "custom") {
    if (!customPassword || customPassword.length < 6) {
      toast.error(m.ui_copy_password_must_be_at_least_6_characters_921652ea());
      return;
    }
    if (customPassword !== confirmPassword) {
      toast.error(m.setup_bootstrap_err_password_mismatch());
      return;
    }
  }

  // Validate channel availability
  const selectedChannelObj = availableChannels.find(
    (c) => c.id === deliveryChannel,
  );
  if (
    selectedChannelObj &&
    !selectedChannelObj.isAvailable &&
    deliveryChannel !== "manual"
  ) {
    toast.error(
      m.settings_ui_delivery_channel_not_enabled({
        channel: selectedChannelObj.name,
      }),
    );
    return;
  }

  isSubmitting = true;
  try {
    const payload: ProvisionUserRequest = {
      actor_type: personaType,
      roles: [selectedRole],
      preferred_username: finalUsername,
      delivery_channel: deliveryChannel,
      group_ids: selectedGroupIds.length > 0 ? selectedGroupIds : undefined,
    };

    // Strict Persona Linkage: reusing authoritative person_id
    if (personaType === "employee" && selectedEmployeeId) {
      payload.employee_id = selectedEmployeeId;
      if (currentEmployee?.person_id) {
        payload.person_id = currentEmployee.person_id;
      }
    } else if (personaType === "student" && selectedStudentId) {
      payload.student_id = selectedStudentId;
      if (currentStudent?.person?.id) {
        payload.person_id = currentStudent.person.id;
      }
    } else if (personaType === "guardian" && selectedGuardianPersonId) {
      payload.guardian_id = selectedGuardianPersonId;
      payload.person_id = selectedGuardianPersonId;
    }

    payload.full_name = fullName || undefined;
    payload.full_name_ar = fullNameAr || undefined;
    payload.email = email || undefined;
    payload.phone = phone || undefined;

    if (passwordMode === "custom") {
      payload.custom_password = customPassword;
    }

    const result = await api.provisionUser(payload);
    uiStore.setPreference(preferenceScope(), "users.personaType", personaType);

    // Invalidate caches
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: queryKeys.auth.users() }),
      queryClient.invalidateQueries({ queryKey: ["users_paginated", orgId] }),
      queryClient.invalidateQueries({ queryKey: queryKeys.employee.all }),
      queryClient.invalidateQueries({ queryKey: queryKeys.student.all }),
    ]);

    toast.success(
      m.settings_ui_user_account_provisioned({ username: finalUsername }),
    );

    const displayName = l(fullNameAr, fullName) || fullName || finalUsername;
    open = false;
    onsuccess?.(result, displayName);
  } catch (err: any) {
    console.error("User provisioning error:", err);
    toast.error(
      err?.message || m.ui_copy_failed_to_provision_user_account_a5de6e16(),
    );
  } finally {
    isSubmitting = false;
  }
}
</script>

<Sheet.Root bind:open>
  <Sheet.Content
    side="end"
    contentClass="data-[side=end]:sm:!max-w-xl data-[side=end]:md:!max-w-2xl data-[side=end]:lg:!max-w-3xl"
    class="h-full w-full p-0 flex flex-col overflow-hidden"
  >
    <form
      onsubmit={(e) => {
        e.preventDefault();
        handleSubmit();
      }}
      class="flex flex-col h-full overflow-hidden gap-0 bg-background text-foreground"
    >
      <Sheet.Header class="px-6 py-4 border-b border-border shrink-0 text-start flex flex-row items-center justify-between">
        <Sheet.Title class="text-sm font-semibold text-foreground">
          {m.ui_copy_provision_user_account_796336f2()}
        </Sheet.Title>
      </Sheet.Header>

      <div class="flex-1 min-h-0 overflow-y-auto px-6 py-5 scrollbar-hide">
        <div class="flex flex-col gap-6">
          <!-- 1. Persona & Target Entity Selection -->
          <section class="flex flex-col gap-3">
            <h3 class="text-xs font-semibold text-foreground">
              {m.ui_copy_account_persona_target_entity_a82adc96()}
            </h3>

            <!-- Persona Grid -->
            <div class="grid grid-cols-2 sm:grid-cols-4 gap-2">
              <button
                type="button"
                class="flex items-center justify-center px-3 py-2.5 rounded-md border text-center text-xs transition-colors cursor-pointer {personaType === 'employee' ? 'border-primary bg-primary/5 font-semibold text-foreground' : 'border-border text-muted-foreground hover:bg-muted/40 hover:text-foreground'}"
                onclick={() => handlePersonaChange("employee")}
              >
                {m.ui_copy_employee_d0311cb2()}
              </button>

              <button
                type="button"
                class="flex items-center justify-center px-3 py-2.5 rounded-md border text-center text-xs transition-colors cursor-pointer {personaType === 'student' ? 'border-primary bg-primary/5 font-semibold text-foreground' : 'border-border text-muted-foreground hover:bg-muted/40 hover:text-foreground'}"
                onclick={() => handlePersonaChange("student")}
              >
                {m.common_ledger_entity_student()}
              </button>

              <button
                type="button"
                class="flex items-center justify-center px-3 py-2.5 rounded-md border text-center text-xs transition-colors cursor-pointer {personaType === 'guardian' ? 'border-primary bg-primary/5 font-semibold text-foreground' : 'border-border text-muted-foreground hover:bg-muted/40 hover:text-foreground'}"
                onclick={() => handlePersonaChange("guardian")}
              >
                {m.common_users_filter_guardian()}
              </button>

              <button
                type="button"
                class="flex items-center justify-center px-3 py-2.5 rounded-md border text-center text-xs transition-colors cursor-pointer {personaType === 'custom' ? 'border-primary bg-primary/5 font-semibold text-foreground' : 'border-border text-muted-foreground hover:bg-muted/40 hover:text-foreground'}"
                onclick={() => handlePersonaChange("custom")}
              >
                {m.common_onboarding_break_custom()}
              </button>
            </div>

            <!-- Persona Picker (Employee) -->
            {#if personaType === "employee"}
              <FormField id="emp_picker" label={m.ui_copy_linked_employee_profile_2de2ffb8()} required>
                {#snippet children()}
                <SearchableSelect
                  id="emp_picker"
                  items={rawEmployees}
                  value={selectedEmployeeId}
                  placeholder={m.ui_copy_search_by_name_id_or_department_3f1dc5aa()}
                  emptyText={m.ui_copy_no_employees_found_3814cebc()}
                  getItemValue={(emp: EmployeeDetailDto) => emp.id}
                  getItemLabel={(emp: EmployeeDetailDto) =>
                    l(
                      `${emp.first_name_ar || ""} ${emp.last_name_ar || ""}`.trim(),
                      `${emp.first_name} ${emp.last_name}`.trim(),
                    ) || `${emp.first_name} ${emp.last_name}`}
                  getItemSubtitle={(emp: EmployeeDetailDto) =>
                    `${emp.employee_number || "—"} • ${l(emp.department, emp.department) || emp.employee_type}`}
                  getItemBadge={(emp: EmployeeDetailDto) =>
                    emp.user_id ? m.ui_copy_has_account_ffd704f7() : m.ui_copy_available_eebdcd8c()}
                  onchange={handleSelectEmployee}
                />
                {/snippet}
              </FormField>

              {#if currentEmployee}
                <p class="text-xs px-3 py-2 rounded-md border border-border {currentEmployee.user_id ? 'text-amber-600 dark:text-amber-400 bg-amber-500/10' : 'text-emerald-600 dark:text-emerald-400 bg-emerald-500/10'}">
                  {currentEmployee.user_id
                    ? l(
                        m.settings_ui_employee_already_has_account(),
                        "Employee already has an account. Credentials will update their original Person identity.",
                      )
                    : l(
                        m.settings_ui_employee_account_link_description(),
                        "Account will link directly to employee record without duplicating person details.",
                      )}
                </p>
              {/if}
            {:else if personaType === "student"}
              <FormField id="std_picker" label={m.ui_copy_linked_student_profile_72144e3a()} required>
                {#snippet children()}
                <SearchableSelect
                  id="std_picker"
                  items={rawStudents}
                  value={selectedStudentId}
                  placeholder={m.ui_copy_search_by_name_student_or_class_7958c831()}
                  emptyText={m.common_table_no_students()}
                  getItemValue={(std: StudentDetailDto) => std.student?.id || ""}
                  getItemLabel={(std: StudentDetailDto) =>
                    l(
                      `${std.person?.first_name_ar || ""} ${std.person?.last_name_ar || ""}`.trim(),
                      `${std.person?.first_name || ""} ${std.person?.last_name || ""}`.trim(),
                    ) || m.common_ledger_entity_student()}
                  getItemSubtitle={(std: StudentDetailDto) =>
                    std.student?.student_number || "—"}
                  getItemBadge={(std: StudentDetailDto) =>
                    std.student?.user_id ? m.ui_copy_has_account_ffd704f7() : m.ui_copy_available_eebdcd8c()}
                  onchange={handleSelectStudent}
                />
                {/snippet}
              </FormField>

              {#if currentStudent}
                <p class="text-xs px-3 py-2 rounded-md border border-border {currentStudent.student?.user_id ? 'text-amber-600 dark:text-amber-400 bg-amber-500/10' : 'text-emerald-600 dark:text-emerald-400 bg-emerald-500/10'}">
                  {currentStudent.student?.user_id
                    ? l(
                        m.settings_ui_student_already_has_account(),
                        "This student already has an active user account.",
                      )
                    : l(
                        m.settings_ui_student_account_link_description(),
                        "Account will link directly to the student record without duplicate Person row.",
                      )}
                </p>
              {/if}
            {:else if personaType === "guardian"}
              <div class="flex flex-col gap-3">
                <FormField id="g_std_picker" label={m.ui_copy_select_student_to_find_linked_guardians_0f20f702()}>
                  {#snippet children()}
                  <SearchableSelect
                    id="g_std_picker"
                    items={rawStudents}
                    value={selectedGuardianStudentId}
                    placeholder={m.ui_copy_search_student_by_name_or_number_494f6958()}
                    emptyText={m.common_table_no_students()}
                    getItemValue={(std: StudentDetailDto) => std.student?.id || ""}
                    getItemLabel={(std: StudentDetailDto) =>
                      l(
                        `${std.person?.first_name_ar || ""} ${std.person?.last_name_ar || ""}`.trim(),
                        `${std.person?.first_name || ""} ${std.person?.last_name || ""}`.trim(),
                      ) || m.common_ledger_entity_student()}
                    getItemSubtitle={(std: StudentDetailDto) =>
                      std.student?.student_number || "—"}
                    onchange={handleSelectGuardianStudent}
                  />
                  {/snippet}
                </FormField>

                {#if isLoadingGuardians}
                  <div class="flex items-center gap-2 text-xs text-muted-foreground p-2">
                    <LoadingIndicator class="text-primary" size={13} />
                    <span>{m.ui_copy_loading_registered_guardians_16d08b44()}</span>
                  </div>
                {:else if selectedGuardianStudentId}
                  {#if guardianList.length > 0}
                    <div class="flex flex-col gap-1.5">
                      <Label class="text-xs font-medium">{m.ui_copy_select_guardian_to_link_account_700d1ac5()}</Label>
                      <div class="grid grid-cols-1 sm:grid-cols-2 gap-2">
                        {#each guardianList as g (g.id)}
                          <button
                            type="button"
                            class="flex flex-col items-start gap-1 p-2.5 rounded-md border text-start transition-colors cursor-pointer {selectedGuardianPersonId === g.guardian_id ? 'border-primary bg-primary/5 font-semibold' : 'border-border hover:bg-muted/40'}"
                            onclick={() => handleSelectGuardianRecord(g)}
                          >
                            <div class="flex items-center justify-between w-full gap-2">
                              <span class="text-xs text-foreground">{l(g.relationship_ar, g.relationship) || g.relationship}</span>
                              {#if g.is_primary}
                                <Badge variant="outline" class="text-[10px] bg-primary/10 text-primary border-primary/20">{m.ui_copy_primary_13a3febb()}</Badge>
                              {/if}
                            </div>
                            {#if g.work_phone}
                              <span class="text-[11px] font-mono text-muted-foreground">{g.work_phone}</span>
                            {/if}
                          </button>
                        {/each}
                      </div>
                    </div>
                  {:else}
                    <p class="text-xs text-muted-foreground p-2.5 bg-muted/30 rounded-md border border-border">
                      {m.ui_copy_no_registered_guardians_found_you_may_fill_0fe73d2f()}
                    </p>
                  {/if}
                {/if}
              </div>
            {/if}
          </section>

          <!-- 2. Account & Demographic Details -->
          <section class="flex flex-col gap-4 border-t border-border pt-5">
            <h3 class="text-xs font-semibold text-foreground">
              {m.ui_copy_identity_account_details_b5154e18()}
            </h3>

            <!-- Full Name (Bilingual with local translation suggestion) -->
            <BilingualNameFields
              arId="dt_user_name_ar"
              enId="dt_user_name_en"
              arLabel={m.ui_copy_full_name_ar_9214cac5()}
              enLabel={m.ui_copy_full_name_en_84cacaf7()}
              bind:arValue={fullNameAr}
              bind:enValue={fullName}
              arPlaceholder={m.settings_ui_user_name_arabic_example()}
              enPlaceholder={m.settings_ui_user_name_english_example()}
              kind="person-name"
              requestSuggestion={suggestLocalTranslation}
              disabled={isSubmitting}
              loadingMessage={m.bilingual_entry_loading()}
              failureMessage={m.bilingual_entry_failure()}
            />

            <!-- Username & Role Grid -->
            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <FormField id="dt_username" label={m.ui_copy_username_handle_914729f0()} required>
                {#snippet children()}
                <div class="flex items-center gap-2">
                  <Input
                    id="dt_username"
                    type="text"
                    placeholder={m.settings_ui_username_example()}
                    bind:value={username}
                    disabled={isSubmitting}
                    class="h-9 text-xs font-mono lowercase flex-1"
                    required
                  />
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    class="h-9 shrink-0 text-xs"
                    disabled={isSubmitting}
                    onclick={generateSuggestedUsername}
                  >
                    {m.ui_copy_suggest_5645a4c7()}
                  </Button>
                </div>
                {/snippet}
              </FormField>

              <FormField id="dt_role" label={m.ui_copy_system_role_ae5b071c()} required>
                {#snippet children()}
                <RoleSelect
                  bind:value={selectedRole}
                  disabled={isSubmitting}
                  size="sm"
                />
                {/snippet}
              </FormField>
            </div>

            <!-- Contact Details Grid -->
            <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <FormField id="dt_email" label={m.employees_email()}>
                {#snippet children()}
                <Input
                  id="dt_email"
                  type="email"
                  placeholder={m.settings_ui_email_example()}
                  bind:value={email}
                  disabled={isSubmitting}
                  class="h-9 text-xs"
                />
                {/snippet}
              </FormField>

              <FormField id="dt_phone" label={m.ui_copy_phone_number_d163a03d()}>
                {#snippet children()}
                <PhoneInput
                  id="dt_phone"
                  bind:value={phone}
                  disabled={isSubmitting}
                />
                {/snippet}
              </FormField>
            </div>
          </section>

          <!-- 3. Password & Security -->
          <section class="flex flex-col gap-3 border-t border-border pt-5">
            <h3 class="text-xs font-semibold text-foreground">
              {m.ui_copy_password_security_0d1cc84e()}
            </h3>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              <button
                type="button"
                class="flex flex-col gap-1 p-3 rounded-md border text-start transition-colors cursor-pointer {passwordMode === 'auto' ? 'border-primary bg-primary/5 font-medium' : 'border-border hover:bg-muted/40'}"
                onclick={() => (passwordMode = "auto")}
              >
                <div class="flex items-center justify-between gap-2 w-full">
                  <span class="text-xs text-foreground">{m.ui_copy_auto_generate_password_b761f0fd()}</span>
                  <Badge variant="outline" class="text-[10px] px-1.5 py-0 bg-primary/10 text-primary border-primary/20">{m.ui_copy_recommended_4917dbf2()}</Badge>
                </div>
                <span class="text-[11px] font-normal text-muted-foreground leading-normal">
                  {m.ui_copy_secure_12_char_temp_password_shown_once_on_75af1dae()}
                </span>
              </button>

              <button
                type="button"
                class="flex flex-col gap-1 p-3 rounded-md border text-start transition-colors cursor-pointer {passwordMode === 'custom' ? 'border-primary bg-primary/5 font-medium' : 'border-border hover:bg-muted/40'}"
                onclick={() => (passwordMode = "custom")}
              >
                <span class="text-xs text-foreground">{m.ui_copy_custom_password_c4ade6bf()}</span>
                <span class="text-[11px] font-normal text-muted-foreground leading-normal">
                  {m.ui_copy_specify_a_direct_custom_password_748d3be2()}
                </span>
              </button>
            </div>

            {#if passwordMode === "custom"}
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1">
                <FormField id="dt_pass" label={m.settings_security_new_password()} required>
                  {#snippet children()}
                  <div class="flex items-center gap-2">
                    <Input
                      id="dt_pass"
                      type={showPassword ? "text" : "password"}
                      placeholder="••••••••••••"
                      bind:value={customPassword}
                      disabled={isSubmitting}
                      class="h-9 text-xs font-mono flex-1"
                    />
                    <Button
                      type="button"
                      variant="outline"
                      size="icon"
                      class="h-9 w-9 shrink-0 text-muted-foreground hover:text-foreground cursor-pointer"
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
                  {/snippet}
                </FormField>

                <FormField id="dt_pass_confirm" label={m.settings_security_confirm_password()} required>
                  {#snippet children()}
                  <Input
                    id="dt_pass_confirm"
                    type={showPassword ? "text" : "password"}
                    placeholder="••••••••••••"
                    bind:value={confirmPassword}
                    disabled={isSubmitting}
                    class="h-9 text-xs font-mono"
                  />
                  {/snippet}
                </FormField>
              </div>
            {/if}
          </section>

          <!-- 4. Delivery Channels & Groups -->
          <section class="flex flex-col gap-3 border-t border-border pt-5">
            <h3 class="text-xs font-semibold text-foreground">
              {m.ui_copy_delivery_channels_connected_gateways_31a74a07()}
            </h3>

            <div class="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              {#each availableChannels as channel (channel.id)}
                <button
                  type="button"
                  class="flex flex-col gap-1 p-3 rounded-md border text-start transition-colors cursor-pointer {deliveryChannel === channel.id ? 'border-primary bg-primary/5' : (channel.isAvailable ? 'border-border hover:bg-muted/40' : 'border-border/50 opacity-60 bg-muted/10')}"
                  onclick={() => {
                    if (channel.isAvailable) {
                      deliveryChannel = channel.id;
                    } else {
                      toast.info(m.ui_integration_not_configured({ channelName: channel.name }));
                    }
                  }}
                >
                  <div class="flex items-center justify-between gap-2 w-full">
                    <span class="text-xs font-semibold text-foreground truncate">{channel.name}</span>
                    {#if channel.badge}
                      <Badge
                        variant={channel.isAvailable ? "default" : "outline"}
                        class="text-[10px] px-1.5 py-0 shrink-0 font-normal {channel.isAvailable ? 'bg-primary/10 text-primary border-primary/20' : 'text-muted-foreground'}"
                      >
                        {channel.badge}
                      </Badge>
                    {/if}
                  </div>
                  <span class="text-[11px] text-muted-foreground line-clamp-1 leading-normal">
                    {channel.desc}
                  </span>
                </button>
              {/each}
            </div>

            <div class="pt-3 border-t border-border/60">
              <div class="flex items-center justify-between">
                <span class="text-xs font-medium text-foreground">
                  {m.ui_copy_user_groups_fa7b35be()}
                </span>
                <button
                  type="button"
                  class="text-xs text-primary hover:underline cursor-pointer"
                  onclick={() => (showGroupsSection = !showGroupsSection)}
                >
                  {showGroupsSection ? m.ui_copy_hide_5290eebc() : m.ui_copy_assign_groups_6067d0c9()}
                </button>
              </div>

              {#if showGroupsSection}
                <div class="mt-2 p-3 rounded-md border border-border bg-card">
                  <GroupSelector
                    {orgId}
                    bind:selectedGroupIds
                    maxHeight="max-h-40"
                  />
                </div>
              {:else if selectedGroupIds.length > 0}
                <div class="flex items-center gap-2 mt-1.5">
                  <Badge variant="secondary" class="text-[10px]">
                    {selectedGroupIds.length} {m.ui_copy_groups_selected_dded0212()}
                  </Badge>
                </div>
              {/if}
            </div>
          </section>
        </div>
      </div>

      <div class="px-6 py-3.5 border-t border-border flex items-center justify-end gap-2 shrink-0 bg-background">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onclick={() => (open = false)}
          disabled={isSubmitting}
        >
          {m.common_action_cancel()}
        </Button>
        <Button
          type="submit"
          size="sm"
          disabled={isSubmitting || !username.trim()}
        >
          {#if isSubmitting}
            <LoadingIndicator size={14} />
            <span>{m.common_state_saving()}</span>
          {:else}
            <span>{m.ui_copy_provision_user_3502e985()}</span>
          {/if}
        </Button>
      </div>
    </form>
  </Sheet.Content>
</Sheet.Root>
