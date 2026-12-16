<script lang="ts">
import { untrack } from "svelte";
import { z } from "zod";
import * as m from "$lib/paraglide/messages";
import { api } from "$lib/api";
import type { LiveProvider } from "$lib/api/domains/live";
import ConnectedIntegrationsBar from "$lib/shared/components/connected-integrations-bar.svelte";
import { FormController } from "$lib/shared/forms/form-controller.svelte";
import { suggestLocalTranslation } from "$lib/shared/translation/local-engine";
import { FormField, toast } from "@orbis/ui";
import { BilingualNameFields } from "@orbis/ui/bilingual-name-fields";
import { Button } from "@orbis/ui/button";
import { Input } from "@orbis/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from "@orbis/ui/select";
import { SheetHeader, SheetTitle } from "@orbis/ui/sheet";

const liveSessionSchema = z
  .object({
    title: z.string().trim().optional(),
    title_ar: z.string().trim().optional(),
    provider: z.enum([
      "livekit",
      "external_zoom",
      "external_meet",
      "external_jitsi",
      "external_url",
    ]),
    external_join_url: z.string().trim().optional(),
  })
  .refine((d) => Boolean(d.title?.trim() || d.title_ar?.trim()), {
    path: ["title_ar"],
    message: m.live_title_required(),
  })
  .refine(
    (d) => {
      if (d.provider === "livekit") return true;
      const url = d.external_join_url?.trim() ?? "";
      return url.startsWith("https://") || url.startsWith("http://");
    },
    {
      path: ["external_join_url"],
      message: m.live_external_url_placeholder(),
    },
  );

type LiveSessionDraft = {
  title: string;
  title_ar: string;
  provider: LiveProvider;
  external_join_url: string;
};

let {
  orgId,
  onSuccess,
  onCancel,
}: {
  orgId: string;
  onSuccess: () => void;
  onCancel: () => void;
} = $props();

const form = new FormController<
  LiveSessionDraft,
  z.infer<typeof liveSessionSchema>
>({
  initialValues: untrack(() => ({
    title: "",
    title_ar: "",
    provider: "livekit" as LiveProvider,
    external_join_url: "",
  })),
  schema: liveSessionSchema,
});

function fieldError(field: string): string | undefined {
  return form.errors[field]?.[0];
}

function providerLabel(provider: LiveProvider): string {
  switch (provider) {
    case "livekit":
      return m.live_provider_livekit();
    case "external_zoom":
      return m.live_provider_zoom();
    case "external_meet":
      return m.live_provider_meet();
    case "external_jitsi":
      return m.live_provider_jitsi();
    case "external_url":
      return m.live_provider_url();
  }
}

async function handleSubmit(e: SubmitEvent) {
  e.preventDefault();
  const submitted = await form.submit(async (draft) => {
    try {
      const en = draft.title?.trim() ?? "";
      const ar = draft.title_ar?.trim() ?? "";
      await api.createLiveSession({
        title: en || ar,
        title_ar: ar || en || null,
        provider: draft.provider,
        external_join_url:
          draft.provider === "livekit"
            ? null
            : draft.external_join_url?.trim() || null,
      });
    } catch (err) {
      toast.error(err instanceof Error ? err.message : m.live_create_failed());
      throw err;
    }
  });
  if (submitted) {
    toast.success(m.live_created_toast());
    form.reset();
    onSuccess();
  } else if (form.formError) {
    toast.error(form.formError);
  }
}
</script>

<form onsubmit={handleSubmit} class="flex flex-col h-full overflow-hidden gap-0">
  <SheetHeader class="text-start select-none px-6 py-4 border-b border-border/40 shrink-0">
    <SheetTitle class="text-xl font-bold text-foreground">
      {m.live_new_session()}
    </SheetTitle>
  </SheetHeader>

  <div class="flex-1 overflow-y-auto p-6 flex flex-col gap-5 scrollbar-hide">
    <ConnectedIntegrationsBar
      {orgId}
      providerIds={["zoom", "google-meet", "jitsi-meet"]}
      selectedProvider={form.values.provider === "external_zoom"
        ? "zoom"
        : form.values.provider === "external_meet"
          ? "google-meet"
          : form.values.provider === "external_jitsi"
            ? "jitsi-meet"
            : undefined}
      onSelect={(id) => {
        if (id === "zoom") form.values.provider = "external_zoom";
        else if (id === "google-meet") form.values.provider = "external_meet";
        else if (id === "jitsi-meet") form.values.provider = "external_jitsi";
      }}
    />

    <BilingualNameFields
      arId="live_title_ar"
      enId="live_title_en"
      arLabel={m.live_title_ar_label()}
      enLabel={m.live_title_label()}
      bind:arValue={form.values.title_ar}
      bind:enValue={form.values.title}
      arError={fieldError("title_ar")}
      enError={fieldError("title")}
      onArBlur={() => form.markTouched("title_ar")}
      onEnBlur={() => form.markTouched("title")}
      kind="label"
      requestSuggestion={suggestLocalTranslation}
      arRequired
      disabled={form.isSubmitting}
      loadingMessage={m.bilingual_entry_loading()}
      failureMessage={m.bilingual_entry_failure()}
    />

    <FormField
      label={m.live_provider_label()}
      id="live_provider"
      error={fieldError("provider")}
    >
      {#snippet children()}
        <Select
          type="single"
          value={form.values.provider}
          onValueChange={(value) => {
            form.values.provider = value as LiveProvider;
          }}
        >
          <SelectTrigger class="w-full">
            <span>{providerLabel(form.values.provider)}</span>
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="livekit">{m.live_provider_livekit()}</SelectItem>
            <SelectItem value="external_zoom">{m.live_provider_zoom()}</SelectItem>
            <SelectItem value="external_meet">{m.live_provider_meet()}</SelectItem>
            <SelectItem value="external_jitsi">{m.live_provider_jitsi()}</SelectItem>
            <SelectItem value="external_url">{m.live_provider_url()}</SelectItem>
          </SelectContent>
        </Select>
      {/snippet}
    </FormField>

    {#if form.values.provider !== "livekit"}
      <FormField
        label={m.live_provider_url()}
        id="live_external_join_url"
        error={fieldError("external_join_url")}
        required
      >
        {#snippet children()}
          <Input
            id="live_external_join_url"
            type="url"
            bind:value={form.values.external_join_url}
            placeholder={m.live_external_url_placeholder()}
          />
        {/snippet}
      </FormField>
    {/if}
  </div>

  <div class="px-6 py-3 border-t border-border/40 flex gap-2 justify-end shrink-0 bg-background/50">
    <Button
      type="button"
      variant="ghost"
      onclick={onCancel}
      disabled={form.isSubmitting}
    >
      {m.common_action_cancel()}
    </Button>
    <Button
      type="submit"
      variant="lime"
      class="font-semibold"
      disabled={form.isSubmitting}
    >
      {form.isSubmitting ? m.common_state_saving() : m.common_action_save()}
    </Button>
  </div>
</form>
