<!--
  @component BootstrapWizard
  Master orchestrator for clean organization bootstrap, regional calibration,
  and initial administrator initialization.
  Floating minimal header & footer with 6 progressive steps:
  1. Mulverse Intro -> 2. Blueprint -> 3. Organization -> 4. Administrator -> 5. MFA (Skippable) -> 6. Launch Review.
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { onMount, untrack } from "svelte";
import { goto } from "$app/navigation";
import { resolve } from "$app/paths";
import type { ResolvedPathname } from "$app/types";
import { createMutation } from "@tanstack/svelte-query";
import { api } from "#lib/api/client";
import type { BootstrapRequest, BootstrapResult } from "#lib/api/types";
import { authStore, licenseStore } from "#lib/stores";
import { Button, LoadingIndicator, toast } from "@orbis/ui";
import { extractErrorMessage } from "#lib/api";
import { localizeHref, getLocale } from "#lib/paraglide/runtime";
import { localeState } from "#lib/core/i18n";
import {
  type OnboardingStep,
  type OnboardingFormModel,
  INITIAL_ONBOARDING_VALUES,
} from "./types";
import OnboardingFooter from "./components/onboarding-footer.svelte";
import StepReleaseIntro from "./components/step-release-intro.svelte";
import StepBlueprint from "./components/step-blueprint.svelte";
import StepOrganization from "./components/step-organization.svelte";
import StepRegion from "./components/step-region.svelte";
import StepAdmin from "./components/step-admin.svelte";
import StepMfa from "./components/step-mfa.svelte";
import StepReview from "./components/step-review.svelte";
import MfaEnrollModal from "#lib/features/auth/components/mfa-enroll-modal.svelte";
import OnboardingHeader from "./components/onboarding-header.svelte";
import SetupWorkspace from "#lib/shared/components/setup-workspace.svelte";
import {
  applySetupRegion,
  detectSetupRegion,
  type RegionDerivedField,
} from "./setup-regions";
import { buildBootstrapRequest } from "./bootstrap-request";
import {
  type BootstrapValidationCode,
  bootstrapFormSchema,
  normalizeBootstrapForm,
  validateBootstrapForm,
  validateBootstrapStep,
} from "./bootstrap-validation";
import { FormController } from "#lib/shared/forms/form-controller.svelte";

let currentStep = $state<OnboardingStep>("intro");
const form = untrack(
  () =>
    new FormController<OnboardingFormModel>({
      initialValues: {
        ...INITIAL_ONBOARDING_VALUES,
        locale: getLocale().startsWith("ar") ? "ar-SA" : "en-US",
      },
      schema: bootstrapFormSchema,
      normalize: normalizeBootstrapForm,
    }),
);
let errors = $state<Record<string, string>>({});
const bootstrapMutation = createMutation(() => ({
  mutationFn: (request: BootstrapRequest) => api.bootstrapOrganization(request),
}));
const isSubmitting = $derived(form.isSubmitting || bootstrapMutation.isPending);
let isComplete = $state(false);
let postBootstrapError = $state<string | null>(null);
let bootstrapResult = $state<BootstrapResult | null>(null);
let isCheckingBootstrap = $state(true);
let bootstrapStatusError = $state<string | null>(null);
let isMfaEnrollmentOpen = $state(false);
let dirtyRegionFields = $state<Set<RegionDerivedField>>(new Set());

function markRegionFieldDirty(field: RegionDerivedField) {
  if (!dirtyRegionFields.has(field)) {
    dirtyRegionFields = new Set([...dirtyRegionFields, field]);
  }
}

const steps: Array<{ id: OnboardingStep }> = [
  { id: "intro" },
  { id: "blueprint" },
  { id: "organization" },
  { id: "region" },
  { id: "admin" },
  { id: "mfa" },
  { id: "review" },
];

const currentStepIndex = $derived(steps.findIndex((s) => s.id === currentStep));
const canGoBack = $derived(currentStepIndex > 0);
const isSkippable = $derived(currentStep === "mfa");
const isLastStep = $derived(currentStep === "review");
function navigateToWorkspace(organizationId: string) {
  return goto(localizeHref(`/${organizationId}`), {
    replaceState: true,
  });
}

const BOOTSTRAP_DRAFT_KEY = "orbis_bootstrap_draft_v1";

function saveBootstrapDraft() {
  if (typeof window === "undefined") return;
  try {
    const {
      adminPassword: _p1,
      adminConfirmPassword: _p2,
      ...safeValues
    } = form.values;
    window.localStorage.setItem(
      BOOTSTRAP_DRAFT_KEY,
      JSON.stringify({ step: currentStep, values: safeValues }),
    );
  } catch {
    // Ignore storage quota / private mode failures
  }
}

function restoreBootstrapDraft() {
  if (typeof window === "undefined") return;
  try {
    const raw = window.localStorage.getItem(BOOTSTRAP_DRAFT_KEY);
    if (!raw) return;
    const parsed = JSON.parse(raw) as {
      step?: OnboardingStep;
      values?: Partial<OnboardingFormModel>;
    };
    if (parsed.values && typeof parsed.values === "object") {
      for (const [k, v] of Object.entries(parsed.values)) {
        if (
          k !== "adminPassword" &&
          k !== "adminConfirmPassword" &&
          v !== undefined
        ) {
          form.setField(k as keyof OnboardingFormModel, v as never);
        }
      }
    }
    if (parsed.step && steps.some((s) => s.id === parsed.step)) {
      // Passwords are never persisted, so resume at "admin" instead of jumping past it with an empty password.
      currentStep =
        parsed.step === "mfa" || parsed.step === "review"
          ? "admin"
          : parsed.step;
    }
  } catch {
    // Ignore malformed draft
  }
}

function clearBootstrapDraft() {
  if (typeof window === "undefined") return;
  try {
    window.localStorage.removeItem(BOOTSTRAP_DRAFT_KEY);
  } catch {
    // Ignore storage failures
  }
}

async function initializeBootstrap() {
  isCheckingBootstrap = true;
  bootstrapStatusError = null;
  try {
    await authStore.restore();
    const status = await api.bootstrapGetStatus();
    if (status.status === "completed") {
      clearBootstrapDraft();
      const organizationId = authStore.orgId || status.organization_id;
      if (authStore.isAuthenticated && organizationId) {
        await navigateToWorkspace(organizationId);
      } else {
        await goto(localizeHref("/login"), {
          replaceState: true,
        });
      }
      return;
    }
    const env = await api.systemGetEnvironment().catch(() => null);
    applySetupRegion(
      form.values,
      detectSetupRegion(env, form.values.locale) ?? form.values.countryCode,
      form.values.locale,
      dirtyRegionFields,
    );
    restoreBootstrapDraft();
    if (status.status === "in_progress") {
      if (status.organization_name && !form.values.organizationName) {
        form.setField("organizationName", status.organization_name);
      }
      if (status.organization_name_ar && !form.values.organizationNameAr) {
        form.setField("organizationNameAr", status.organization_name_ar);
      }
      if (status.institution_type) {
        const mappedType =
          status.institution_type === "school"
            ? "k12_school"
            : status.institution_type === "institute"
              ? "vocational_institute"
              : status.institution_type;
        if (
          mappedType === "k12_school" ||
          mappedType === "university" ||
          mappedType === "vocational_institute" ||
          mappedType === "language_center" ||
          mappedType === "research_center" ||
          mappedType === "general"
        ) {
          form.setField("institutionType", mappedType);
        }
      }
    }
  } catch (error) {
    bootstrapStatusError = extractErrorMessage(error);
  } finally {
    isCheckingBootstrap = false;
  }
}

onMount(() => {
  void initializeBootstrap();
});

function validateCurrentStep(): boolean {
  const validationErrors = validateBootstrapStep(currentStep, form.values);
  errors = localizeValidationErrors(validationErrors);
  return Object.keys(validationErrors).length === 0;
}

function localizeValidationErrors(
  validationErrors: Partial<Record<string, string>>,
): Record<string, string> {
  const messages: Record<BootstrapValidationCode, () => string> = {
    organizationNameRequired: () =>
      m.ui_onboarding_bootstrap_organization_name_in_english_is_required(),
    adminFirstNameRequired: () =>
      m.ui_onboarding_bootstrap_first_name_is_required(),
    adminLastNameRequired: () =>
      m.ui_onboarding_bootstrap_last_name_is_required(),
    adminEmailRequired: () =>
      m.ui_onboarding_bootstrap_email_address_is_required(),
    adminEmailInvalid: () => m.ui_onboarding_bootstrap_invalid_email_format(),
    adminPasswordRequired: () =>
      m.ui_onboarding_bootstrap_password_is_required(),
    adminPasswordTooShort: () =>
      m.ui_onboarding_bootstrap_password_min_length(),
    adminPasswordMismatch: () => m.setup_bootstrap_err_password_mismatch(),
    timezoneRequired: () => m.ui_onboarding_bootstrap_timezone_is_required(),
    localeRequired: () => m.ui_onboarding_bootstrap_locale_is_required(),
  };
  const isValidationCode = (code: string): code is BootstrapValidationCode =>
    Object.hasOwn(messages, code);

  return Object.fromEntries(
    Object.entries(validationErrors).map(([field, code]) => {
      const localizedMessage =
        code && isValidationCode(code) ? messages[code]() : undefined;
      return [field, localizedMessage ?? code ?? ""];
    }),
  );
}

function firstInvalidStep(
  validationErrors: Partial<Record<string, string>>,
): OnboardingStep {
  if (validationErrors.institutionType || validationErrors.organizationName) {
    return "organization";
  }
  if (validationErrors.timezone || validationErrors.locale) return "region";
  return "admin";
}

function scrollToTop() {
  const container = document.getElementById("onboarding-viewport");
  if (container) {
    container.scrollTo({ top: 0, behavior: "smooth" });
  } else {
    window.scrollTo({ top: 0, behavior: "smooth" });
  }
}

function nextStep() {
  if (!validateCurrentStep()) return;

  if (currentStepIndex < steps.length - 1) {
    currentStep = steps[currentStepIndex + 1].id;
    errors = {};
    saveBootstrapDraft();
    scrollToTop();
  }
}

function prevStep() {
  if (currentStepIndex > 0) {
    currentStep = steps[currentStepIndex - 1].id;
    errors = {};
    scrollToTop();
  }
}

function skipStep() {
  if (currentStep === "mfa") {
    form.setField("enableMfa", false);
  }
  if (currentStepIndex < steps.length - 1) {
    currentStep = steps[currentStepIndex + 1].id;
    errors = {};
    saveBootstrapDraft();
    scrollToTop();
  }
}

async function handleLaunchBootstrap() {
  if (isSubmitting || isComplete) return;
  saveBootstrapDraft();

  const validationErrors = validateBootstrapForm(form.values);
  if (Object.keys(validationErrors).length > 0) {
    errors = localizeValidationErrors(validationErrors);
    currentStep = firstInvalidStep(validationErrors);
    scrollToTop();
    return;
  }

  postBootstrapError = null;
  const submitted = await form.submit(async (payload) => {
    const startedAt = Date.now();
    const result = await bootstrapMutation.mutateAsync(
      buildBootstrapRequest(payload),
    );
    if (!result.success) {
      throw new Error(m.ui_onboarding_review_initialization_failed());
    }
    clearBootstrapDraft();
    bootstrapResult = result;

    const elapsedMs = Date.now() - startedAt;
    const minPreparationMs = 6400;
    if (elapsedMs < minPreparationMs) {
      await new Promise((resolve) =>
        setTimeout(resolve, minPreparationMs - elapsedMs),
      );
    }

    try {
      await authStore.login(
        payload.adminEmail.toLowerCase(),
        payload.adminPassword,
      );
    } catch (authErr) {
      postBootstrapError = extractErrorMessage(authErr);
      toast.error(postBootstrapError);
    }

    if (!postBootstrapError && payload.enableMfa) {
      isMfaEnrollmentOpen = true;
    }
  });

  if (submitted) {
    isComplete = true;
  } else if (form.formError) {
    toast.error(form.formError);
  } else if (Object.keys(form.errors).length > 0) {
    const validationErrors = Object.fromEntries(
      Object.entries(form.errors).map(([field, messages]) => [
        field,
        messages[0],
      ]),
    );
    errors = localizeValidationErrors(validationErrors);
    const visibleFields = new Set([
      "organizationName",
      "timezone",
      "locale",
      "adminFirstName",
      "adminLastName",
      "adminEmail",
      "adminPassword",
      "adminConfirmPassword",
    ]);
    const hasVisibleFieldError = Object.keys(validationErrors).some((field) =>
      visibleFields.has(field),
    );
    if (!hasVisibleFieldError) {
      toast.error(
        Object.values(validationErrors).filter(Boolean).join(" ") ||
          m.common_action_failed(),
      );
    } else {
      currentStep = firstInvalidStep(validationErrors);
    }
  }
}

function enterWorkspace() {
  if (postBootstrapError && !authStore.isAuthenticated) {
    goto(localizeHref("/login"), {
      replaceState: true,
    });
    return;
  }
  const orgId = bootstrapResult?.organization_id || authStore.orgId;
  if (orgId) {
    const destination = bootstrapResult?.setup_required
      ? `/${orgId}/onboarding`
      : `/${orgId}`;
    goto(localizeHref(destination), {
      replaceState: true,
    });
  } else {
    goto(localizeHref("/login"), {
      replaceState: true,
    });
  }
}

function finishMfaEnrollment() {
  isMfaEnrollmentOpen = false;
}

function deferMfaEnrollment() {
  if (!isMfaEnrollmentOpen) return;
  isMfaEnrollmentOpen = false;
  toast.error(m.ui_onboarding_mfa_enrollment_deferred());
}
</script>

{#if isCheckingBootstrap}
  <div class="flex h-full w-full items-center justify-center bg-background">
    <LoadingIndicator size="lg" label={m.onboarding_state_loading()} />
  </div>
{:else}
  {#key localeState.revision}
    <SetupWorkspace
      viewportId="onboarding-viewport"
    >
      {#snippet header()}
        {#if !isComplete && !isSubmitting}
          <OnboardingHeader {currentStep} {steps} />
        {/if}
      {/snippet}

      <form
        class="contents"
        onsubmit={(e) => {
          e.preventDefault();
          if (isSubmitting || isComplete) return;
          if (isLastStep) {
            void handleLaunchBootstrap();
          } else {
            nextStep();
          }
        }}
      >
        <button
          type="submit"
          class="sr-only"
          tabindex={-1}
          aria-hidden="true"
        ></button>
        {#if currentStep === "intro"}
          <StepReleaseIntro />
        {:else if currentStep === "blueprint"}
          <StepBlueprint bind:selectedType={form.values.institutionType} />
        {:else if currentStep === "organization"}
          <StepOrganization bind:form={form.values} {errors} />
        {:else if currentStep === "region"}
          <StepRegion
            bind:form={form.values}
            {errors}
            dirtyFields={dirtyRegionFields}
            onFieldDirty={markRegionFieldDirty}
          />
        {:else if currentStep === "admin"}
          <StepAdmin bind:form={form.values} {errors} />
        {:else if currentStep === "mfa"}
          <StepMfa bind:form={form.values} />
        {:else if currentStep === "review"}
          <StepReview
            form={form.values}
            {isSubmitting}
            {isComplete}
            authenticationRequired={Boolean(postBootstrapError && !authStore.isAuthenticated)}
            warnings={bootstrapResult?.warnings ?? []}
            result={bootstrapResult}
            onLaunch={handleLaunchBootstrap}
            onEnterWorkspace={enterWorkspace}
          />
        {/if}
      </form>

      {#snippet footer()}
        {#if !isComplete && !isSubmitting}
          <OnboardingFooter
            {canGoBack}
            canGoNext={!isLastStep}
            {isSkippable}
            {isSubmitting}
            onPrev={prevStep}
            onNext={nextStep}
            onSkip={skipStep}
          />
        {/if}
      {/snippet}
    </SetupWorkspace>
  {/key}

  <MfaEnrollModal
    bind:open={isMfaEnrollmentOpen}
    onSuccess={finishMfaEnrollment}
    onClose={deferMfaEnrollment}
  />
{/if}
