import { toast } from "@orbis/ui";
import * as m from "#lib/paraglide/messages";

export type DownloadStatus = "queued" | "downloading" | "completed" | "failed";
export type DownloadKind = "report" | "bundle" | "update";

export interface DownloadItem {
  id: string;
  name: string;
  kind: DownloadKind;
  status: DownloadStatus;
  progress: number;
  bytesTotal: number;
  bytesTransferred: number;
  savedPath?: string | null;
  error?: string | null;
  createdAt: number;
  updatedAt: number;
  retryData?: {
    mimeType?: string;
    bytesBase64?: string;
  };
}

const STORAGE_KEY = "orbis:ministry-downloads";

function readInitialDownloads(): DownloadItem[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as DownloadItem[];
    if (!Array.isArray(parsed)) return [];
    return parsed.map((item) =>
      item.status === "downloading" || item.status === "queued"
        ? { ...item, status: "failed" as const }
        : item,
    );
  } catch {
    return [];
  }
}

class DownloadsStore {
  items = $state<DownloadItem[]>(readInitialDownloads());

  private persist() {
    if (typeof window === "undefined") return;
    try {
      const compact = this.items
        .slice(0, 50)
        .map(({ retryData: _r, ...rest }) => rest);
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(compact));
    } catch {
      // Ignore storage quota errors
    }
  }

  get activeCount(): number {
    return this.items.filter(
      (item) => item.status === "queued" || item.status === "downloading",
    ).length;
  }

  get completedCount(): number {
    return this.items.filter((item) => item.status === "completed").length;
  }

  get failedCount(): number {
    return this.items.filter((item) => item.status === "failed").length;
  }

  get hasActive(): boolean {
    return this.activeCount > 0;
  }

  startDownload(params: {
    name: string;
    kind: DownloadKind;
    bytesTotal?: number;
    retryData?: DownloadItem["retryData"];
  }): string {
    const id =
      typeof crypto !== "undefined" && "randomUUID" in crypto
        ? crypto.randomUUID()
        : `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    const now = Date.now();
    const item: DownloadItem = {
      id,
      name: params.name,
      kind: params.kind,
      status: "downloading",
      progress: 15,
      bytesTotal: params.bytesTotal ?? 0,
      bytesTransferred: 0,
      createdAt: now,
      updatedAt: now,
      retryData: params.retryData,
    };
    this.items = [item, ...this.items];
    this.persist();
    toast.info(m.ministry_downloads_started_toast({ name: params.name }));
    return id;
  }

  completeDownload(id: string, savedPath?: string | null, bytesTotal?: number) {
    const now = Date.now();
    let targetName = "";
    this.items = this.items.map((item) => {
      if (item.id !== id) return item;
      targetName = item.name;
      const total = bytesTotal ?? item.bytesTotal;
      return {
        ...item,
        status: "completed" as const,
        progress: 100,
        bytesTotal: total,
        bytesTransferred: total,
        savedPath: savedPath ?? item.savedPath,
        error: null,
        updatedAt: now,
      };
    });
    this.persist();
    if (targetName) {
      toast.success(m.ministry_downloads_completed_toast({ name: targetName }));
    }
  }

  failDownload(id: string, error: string) {
    const now = Date.now();
    let targetName = "";
    this.items = this.items.map((item) => {
      if (item.id !== id) return item;
      targetName = item.name;
      return {
        ...item,
        status: "failed" as const,
        error,
        updatedAt: now,
      };
    });
    this.persist();
    if (targetName) {
      toast.error(m.ministry_downloads_failed_toast({ name: targetName }));
    }
  }

  dismiss(id: string) {
    this.items = this.items.filter((item) => item.id !== id);
    this.persist();
  }

  clearCompleted() {
    this.items = this.items.filter((item) => item.status !== "completed");
    this.persist();
  }

  async saveBase64File(
    fileName: string,
    base64Data: string,
    kind: DownloadKind = "report",
  ) {
    const binary = atob(base64Data);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }

    const id = this.startDownload({
      name: fileName,
      kind,
      bytesTotal: bytes.length,
    });

    try {
      const hasTauri =
        typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
      if (hasTauri) {
        const [{ save }, { writeFile }] = await Promise.all([
          import("@tauri-apps/plugin-dialog"),
          import("@tauri-apps/plugin-fs"),
        ]);
        const target = await save({ defaultPath: fileName });
        if (!target) {
          this.dismiss(id);
          return;
        }
        await writeFile(target, bytes);
        this.completeDownload(id, target, bytes.length);
        return;
      }

      const blob = new Blob([bytes], { type: "application/pdf" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = fileName;
      a.click();
      URL.revokeObjectURL(url);
      this.completeDownload(id, fileName, bytes.length);
    } catch (error) {
      this.failDownload(
        id,
        error instanceof Error ? error.message : String(error),
      );
    }
  }
}

export const downloadsStore = new DownloadsStore();
