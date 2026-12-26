import { isDesktopApp, getDesktopWindowLabel } from "#lib/api/runtime";

export function registerTrayStop(stop: () => void) {
  if (!isDesktopApp) return;
  let disposed = false;
  let remove: (() => void) | undefined;
  let active = false;
  const label = getDesktopWindowLabel();
  const bridge = import("@tauri-apps/api/event");

  async function report(sharing: boolean) {
    if (!label || active === sharing) return;
    active = sharing;
    try {
      const { emit } = await bridge;
      await emit("live-sharing-state", [label, sharing]);
    } catch (error) {
      console.warn("Cannot update tray sharing state", error);
    }
  }

  void bridge
    .then(({ listen }) => listen("live-stop-sharing", stop))
    .then((unlisten) => {
      if (disposed) unlisten();
      else remove = unlisten;
    })
    .catch((error: unknown) =>
      console.warn("Tray controls unavailable", error),
    );

  return {
    report,
    destroy() {
      disposed = true;
      remove?.();
      void report(false);
    },
  };
}
