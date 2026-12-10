import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { toast } from "@orbis/ui";
import { extractErrorMessage } from "$lib/api";
import * as m from "$lib/paraglide/messages";

export type RevealDownloadedLocation = () => void | Promise<void>;

export function downloadBlob(blob: Blob, filename: string): null {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = filename;
  document.body.appendChild(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);

  return null;
}

export function revealDownloadedPath(path: string): RevealDownloadedLocation {
  return () => revealItemInDir(path);
}

export function createShowInFolderToastAction(
  revealLocation: RevealDownloadedLocation,
) {
  function reportRevealError(error: unknown) {
    console.error("Failed to reveal downloaded file location:", error);
    toast.error(extractErrorMessage(error));
  }

  return {
    label: m.common_docs_action_show_in_folder(),
    onClick: () => {
      try {
        const result = revealLocation();
        if (result) void result.catch(reportRevealError);
      } catch (error) {
        reportRevealError(error);
      }
    },
  };
}

/**
 * Save/download an exported file using the native Tauri save dialog (with a
 * "Show in folder" toast action) on desktop, or browser download fallback.
 */
export async function saveExportedFile(options: {
  data: Blob | Uint8Array | ArrayBuffer | string;
  filename: string;
  mimeType?: string;
  filterName?: string;
  extensions?: string[];
  successMessage?: string;
}): Promise<boolean> {
  const { isTauri } = await import("@tauri-apps/api/core");
  const bytes =
    options.data instanceof Uint8Array
      ? options.data
      : options.data instanceof ArrayBuffer
        ? new Uint8Array(options.data)
        : typeof options.data === "string"
          ? new TextEncoder().encode(options.data)
          : new Uint8Array(await options.data.arrayBuffer());

  const message =
    options.successMessage ??
    m.common_export_saved({ filename: options.filename });

  if (isTauri()) {
    const [{ save }, { writeFile }] = await Promise.all([
      import("@tauri-apps/plugin-dialog"),
      import("@tauri-apps/plugin-fs"),
    ]);
    const ext = options.filename.includes(".")
      ? options.filename.split(".").pop()
      : undefined;
    const path = await save({
      defaultPath: options.filename,
      filters:
        options.extensions?.length || ext
          ? [
              {
                name: options.filterName ?? (ext ? ext.toUpperCase() : "File"),
                extensions: options.extensions ?? (ext ? [ext] : ["*"]),
              },
            ]
          : undefined,
    });
    if (!path) return false;
    await writeFile(path, bytes);
    toast.success(message, {
      action: createShowInFolderToastAction(revealDownloadedPath(path)),
    });
    return true;
  }

  const blob =
    options.data instanceof Blob
      ? options.data
      : new Blob([bytes as BlobPart], {
          type: options.mimeType ?? "application/octet-stream",
        });
  downloadBlob(blob, options.filename);
  toast.success(message);
  return true;
}

const REPORT_MIME_MAP: Record<
  "pdf" | "xlsx" | "csv" | "zip" | "json",
  { mimeType: string; filterName: string }
> = {
  pdf: { mimeType: "application/pdf", filterName: "PDF" },
  xlsx: {
    mimeType:
      "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    filterName: "Excel",
  },
  csv: { mimeType: "text/csv; charset=utf-8", filterName: "CSV" },
  zip: { mimeType: "application/zip", filterName: "ZIP Archive" },
  json: { mimeType: "application/json", filterName: "JSON" },
};

export function saveReportOutput(
  data: Uint8Array,
  filename: string,
  ext: "pdf" | "xlsx" | "csv" | "zip" | "json",
): Promise<boolean> {
  const meta = REPORT_MIME_MAP[ext];
  return saveExportedFile({
    data,
    filename,
    mimeType: meta.mimeType,
    filterName: meta.filterName,
    extensions: [ext],
  });
}
