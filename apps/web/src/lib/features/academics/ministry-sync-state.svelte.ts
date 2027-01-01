import { createQuery, useQueryClient } from "@tanstack/svelte-query";
import * as m from "#lib/paraglide/messages";
import { getLocale } from "#lib/paraglide/runtime";
import {
  api,
  extractErrorMessage,
  type MinistryOfficeEntryDto,
  type MinistrySyncBatchDto,
  type MinistrySyncPreviewDto,
} from "#lib/api";
import { createPeriodsQuery } from "#lib/features/academics/queries";
import { FormController } from "#lib/shared/forms/form-controller.svelte";
import { toast } from "@orbis/ui";
import { z } from "zod";

export type MinistrySyncStep = "setup" | "review" | "complete";
export type MinistrySyncConfirmMode = "send" | "export" | null;

export function createMinistrySyncState(getOrgId: () => string) {
  const queryClient = useQueryClient();

  const form = new FormController({
    initialValues: {
      office_code: "",
      api_url: "",
      school_code: "",
      sync_secret: "",
      period_id: "",
    },
    schema: z.object({
      office_code: z.string().min(1, m.common_form_error_required_fields()),
      api_url: z.string().optional(),
      school_code: z
        .string()
        .trim()
        .min(1, m.common_form_error_required_fields()),
      sync_secret: z.string().optional(),
      period_id: z.string().min(1, m.common_form_error_required_fields()),
    }),
  });

  const officesQuery = createQuery(() => ({
    queryKey: ["ministry-sync", "offices", getOrgId()],
    queryFn: () => api.listMinistryOffices(),
    staleTime: 10 * 60 * 1000,
  }));

  const configQuery = createQuery(() => ({
    queryKey: ["ministry-sync", "config", getOrgId()],
    queryFn: () => api.getMinistrySyncConfig(),
  }));

  const batchesQuery = createQuery(() => ({
    queryKey: ["ministry-sync", "batches", getOrgId()],
    queryFn: () => api.listMinistrySyncBatches(),
  }));

  const periodsQuery = createPeriodsQuery(getOrgId);

  let step = $state<MinistrySyncStep>("setup");
  let isProceeding = $state(false);
  let isTestingConn = $state(false);
  let isSyncing = $state(false);
  let isExporting = $state(false);
  let previewData = $state<MinistrySyncPreviewDto | null>(null);
  let confirmMode = $state<MinistrySyncConfirmMode>(null);
  let hydratedConfig = false;

  $effect(() => {
    const cfg = configQuery.data;
    if (cfg && !hydratedConfig) {
      hydratedConfig = true;
      form.setField("office_code", cfg.office_code);
      form.setField("api_url", cfg.api_url);
      form.setField("school_code", cfg.school_code);
      form.setField("sync_secret", cfg.sync_secret);
    }
  });

  $effect(() => {
    const periods = periodsQuery.data ?? [];
    if (!form.values.period_id && periods.length > 0) {
      form.setField("period_id", periods[0].id);
    }
  });

  const offices = $derived<MinistryOfficeEntryDto[]>(officesQuery.data ?? []);
  const batches = $derived<MinistrySyncBatchDto[]>(batchesQuery.data ?? []);
  const periods = $derived(periodsQuery.data ?? []);

  const selectedOfficeLabel = $derived.by(() => {
    const isAr = getLocale() === "ar";
    const found = offices.find((o) => o.code === form.values.office_code);
    if (!found) return m.ministry_sync_office_placeholder();
    return isAr
      ? `${found.region_ar} — ${found.name_ar}`
      : `${found.region_en} — ${found.name}`;
  });

  const selectedPeriodLabel = $derived.by(() => {
    const isAr = getLocale() === "ar";
    const p = periods.find((item) => item.id === form.values.period_id);
    if (!p) return m.ministry_sync_period_label();
    return isAr && p.name_ar ? p.name_ar : p.name;
  });

  function selectOffice(code: string) {
    form.setField("office_code", code);
    form.markTouched("office_code");
    const found = offices.find((o) => o.code === code);
    if (found) {
      form.setField("api_url", found.api_url);
    }
  }

  function selectPeriod(periodId: string | null) {
    form.setField("period_id", periodId ?? "");
    form.markTouched("period_id");
    previewData = null;
  }

  async function testConnection() {
    isTestingConn = true;
    try {
      const res = await api.testMinistrySyncConnection();
      await queryClient.invalidateQueries({
        queryKey: ["ministry-sync", "config", getOrgId()],
      });
      toast.success(`${m.ministry_sync_connected()}: ${res.office_name}`);
    } catch (err) {
      toast.error(extractErrorMessage(err));
    } finally {
      isTestingConn = false;
    }
  }

  async function saveAndPreview() {
    if (!form.validate()) {
      toast.error(
        Object.values(form.errors).flat()[0] ||
          m.common_form_error_required_fields(),
      );
      return;
    }

    isProceeding = true;
    try {
      const found = offices.find((o) => o.code === form.values.office_code);
      await api.saveMinistrySyncConfig({
        office_code: form.values.office_code,
        api_url: form.values.api_url?.trim() || found?.api_url || null,
        school_code: form.values.school_code.trim(),
        sync_secret: form.values.sync_secret?.trim() || null,
        auto_sync_enabled: false,
      });
      await queryClient.invalidateQueries({
        queryKey: ["ministry-sync", "config", getOrgId()],
      });

      previewData = await api.previewMinistrySync({
        period_id: form.values.period_id,
        sync_type: "grades_and_reports",
      });
      step = "review";
    } catch (err) {
      toast.error(extractErrorMessage(err));
    } finally {
      isProceeding = false;
    }
  }

  async function confirmAndExecute() {
    const mode = confirmMode;
    confirmMode = null;
    if (!mode || !form.values.period_id) return;

    if (mode === "send") {
      isSyncing = true;
      try {
        await api.executeMinistrySync({
          period_id: form.values.period_id,
          sync_type: "grades_and_reports",
          report_codes: previewData?.available_reports ?? [],
        });
        await queryClient.invalidateQueries({
          queryKey: ["ministry-sync", "batches", getOrgId()],
        });
        toast.success(m.ministry_sync_step_complete());
        step = "complete";
      } catch (err) {
        toast.error(extractErrorMessage(err));
      } finally {
        isSyncing = false;
      }
      return;
    }

    isExporting = true;
    try {
      const blob = await api.exportMinistryOfflineBundle({
        period_id: form.values.period_id,
        sync_type: "grades_and_reports",
        report_codes: previewData?.available_reports ?? [],
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `ministry-sync-${form.values.period_id.slice(0, 8)}.orbis-sync`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
      await queryClient.invalidateQueries({
        queryKey: ["ministry-sync", "batches", getOrgId()],
      });
      toast.success(m.ministry_sync_step_complete());
      step = "complete";
    } catch (err) {
      toast.error(extractErrorMessage(err));
    } finally {
      isExporting = false;
    }
  }

  async function refreshBatches() {
    await queryClient.invalidateQueries({
      queryKey: ["ministry-sync", "batches", getOrgId()],
    });
  }

  async function refreshBatch(id: string) {
    try {
      await api.refreshMinistrySyncBatch(id);
      await refreshBatches();
    } catch (err) {
      toast.error(extractErrorMessage(err));
    }
  }

  function resetToSetup() {
    previewData = null;
    step = "setup";
  }

  return {
    form,
    officesQuery,
    configQuery,
    batchesQuery,
    periodsQuery,
    get offices() {
      return offices;
    },
    get batches() {
      return batches;
    },
    get periods() {
      return periods;
    },
    get step() {
      return step;
    },
    set step(v: MinistrySyncStep) {
      step = v;
    },
    get isProceeding() {
      return isProceeding;
    },
    get isTestingConn() {
      return isTestingConn;
    },
    get isSyncing() {
      return isSyncing;
    },
    get isExporting() {
      return isExporting;
    },
    get previewData() {
      return previewData;
    },
    get confirmMode() {
      return confirmMode;
    },
    set confirmMode(v: MinistrySyncConfirmMode) {
      confirmMode = v;
    },
    get selectedOfficeLabel() {
      return selectedOfficeLabel;
    },
    get selectedPeriodLabel() {
      return selectedPeriodLabel;
    },
    selectOffice,
    selectPeriod,
    testConnection,
    saveAndPreview,
    confirmAndExecute,
    refreshBatches,
    refreshBatch,
    resetToSetup,
  };
}

export type MinistrySyncState = ReturnType<typeof createMinistrySyncState>;
