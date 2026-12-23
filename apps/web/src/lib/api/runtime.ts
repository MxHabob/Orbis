export const isDesktopApp = (() => {
  if (typeof window === "undefined") return false;

  const internals = Reflect.get(window, "__TAURI_INTERNALS__");
  return typeof internals?.invoke === "function";
})();

export function getDesktopWindowLabel(): string | null {
  if (!isDesktopApp || typeof window === "undefined") return null;

  const internals = Reflect.get(window, "__TAURI_INTERNALS__");
  const label = internals?.metadata?.currentWindow?.label;
  return typeof label === "string" ? label : null;
}
