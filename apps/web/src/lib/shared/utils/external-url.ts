import { isDesktopApp } from "#lib/api";

/**
 * Open an external URL in the system browser on Desktop (Tauri) or in a new tab on Web.
 */
export async function openExternalUrl(url: string): Promise<void> {
  if (isDesktopApp) {
    try {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(url);
      return;
    } catch {
      // Fall back to window.open when the Tauri opener plugin is unavailable.
    }
  }
  window.open(url, "_blank", "noopener,noreferrer");
}
