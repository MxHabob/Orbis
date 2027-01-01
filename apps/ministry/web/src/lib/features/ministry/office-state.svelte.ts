import { toast } from "@orbis/ui";
import * as m from "#lib/paraglide/messages";
import { ministryApi } from "#lib/api/ministry";
import { downloadsStore } from "#lib/stores/downloads.svelte";
import type {
  Batch,
  BatchDetails,
  OfficeEntry,
  OfficeSettings,
  ReportAttachment,
  School,
} from "#lib/types";

let initialized = false;
let loading = $state(false);
let catalog = $state<OfficeEntry[]>([]);
let settings = $state<OfficeSettings>({
  office_code: "",
  office_name_ar: "",
  office_name: "",
  listen_port: 3100,
});
let schools = $state<School[]>([]);
let batches = $state<Batch[]>([]);
let selectedDetails = $state<BatchDetails | null>(null);
let reviewNotes = $state("");

async function loadAll() {
  loading = true;
  try {
    const [cat, cfg, sch, bts] = await Promise.all([
      ministryApi.listOfficeCatalog(),
      ministryApi.getOfficeSettings(),
      ministryApi.listSchools(),
      ministryApi.listBatches(),
    ]);
    catalog = cat;
    settings = cfg;
    schools = sch;
    batches = bts;
    initialized = true;
  } catch (err) {
    toast.error(String(err));
  } finally {
    loading = false;
  }
}

async function ensureLoaded() {
  if (!initialized) await loadAll();
}

async function openBatch(id: string) {
  try {
    selectedDetails = await ministryApi.getBatchDetails(id);
    reviewNotes = selectedDetails.batch.review_notes ?? "";
  } catch (err) {
    toast.error(String(err));
  }
}

async function reviewBatch(status: "approved" | "rejected") {
  if (!selectedDetails) return;
  try {
    await ministryApi.reviewBatch(
      selectedDetails.batch.id,
      status,
      reviewNotes,
    );
    toast.success(
      status === "approved"
        ? m.ministry_batch_approved_toast()
        : m.ministry_batch_rejected_toast(),
    );
    await loadAll();
    await openBatch(selectedDetails.batch.id);
  } catch (err) {
    toast.error(String(err));
  }
}

async function importOfflineBundle(): Promise<Batch | null> {
  try {
    const imported = await ministryApi.pickAndImportOfflineBundle();
    if (!imported) return null;
    const dlId = downloadsStore.startDownload({
      name: `${imported.school_code}-${imported.period_name}.orbis-sync`,
      kind: "bundle",
    });
    downloadsStore.completeDownload(dlId);
    toast.success(
      `${m.ministry_bundle_imported_toast()} (${imported.grades_count})`,
    );
    await loadAll();
    await openBatch(imported.id);
    return imported;
  } catch (err) {
    toast.error(String(err));
    return null;
  }
}

async function registerSchool(code: string, nameAr: string): Promise<boolean> {
  try {
    await ministryApi.registerSchool(code, nameAr);
    toast.success(m.ministry_school_registered_toast());
    await loadAll();
    return true;
  } catch (err) {
    toast.error(String(err));
    return false;
  }
}

async function saveSettings(next: OfficeSettings) {
  try {
    await ministryApi.saveOfficeSettings(next);
    settings = next;
    toast.success(m.ministry_settings_saved_toast());
  } catch (err) {
    toast.error(String(err));
  }
}

function downloadReportPdf(rep: ReportAttachment) {
  const fileName = rep.title_ar.endsWith(".pdf")
    ? rep.title_ar
    : `${rep.report_code}.pdf`;
  void downloadsStore.saveBase64File(fileName, rep.content_base64, "report");
}

function copyText(text: string) {
  navigator.clipboard?.writeText(text);
  toast.success(m.ministry_copied_toast());
}

export const officeState = {
  get isLoading() {
    return loading;
  },
  get loading() {
    return loading;
  },
  get catalog() {
    return catalog;
  },
  get settings() {
    return settings;
  },
  set settings(val: OfficeSettings) {
    settings = val;
  },
  get office() {
    if (!settings.office_code) return null;
    return {
      code: settings.office_code,
      name_ar: settings.office_name_ar,
      name_en: settings.office_name,
    };
  },
  get schools() {
    return schools;
  },
  get batches() {
    return batches;
  },
  get pendingCount() {
    return batches.filter(
      (b) => b.status !== "approved" && b.status !== "rejected",
    ).length;
  },
  get selectedDetails() {
    return selectedDetails;
  },
  get reviewNotes() {
    return reviewNotes;
  },
  set reviewNotes(val: string) {
    reviewNotes = val;
  },
  loadAll,
  refreshAll: loadAll,
  ensureLoaded,
  openBatch,
  reviewBatch,
  importOfflineBundle,
  registerSchool,
  saveSettings,
  downloadReportPdf,
  copyText,
};

export function useMinistryOffice() {
  return officeState;
}
