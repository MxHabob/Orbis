/**
 * Handles Ctrl/Cmd + Z, Y, and A shortcuts for non-Latin (e.g. Arabic) keyboard layouts
 * where WebKitGTK/Linux reports `e.code === "KeyZ"` with a non-Latin `e.key`.
 */
export function handleEditableShortcutsKeydown(
  e: KeyboardEvent,
  el?: HTMLElement | null,
): boolean {
  if (e.defaultPrevented) return false;
  const mod = e.ctrlKey || e.metaKey;
  if (!mod || e.altKey) return false;

  if (e.code === "KeyZ" && e.key.toLowerCase() !== "z") {
    e.preventDefault();
    document.execCommand(e.shiftKey ? "redo" : "undo");
    return true;
  }
  if (e.code === "KeyY" && !e.shiftKey && e.key.toLowerCase() !== "y") {
    e.preventDefault();
    document.execCommand("redo");
    return true;
  }
  if (e.code === "KeyA" && !e.shiftKey && e.key.toLowerCase() !== "a") {
    e.preventDefault();
    const target = el ?? (e.currentTarget as HTMLElement | null);
    if (target && "select" in target && typeof target.select === "function") {
      target.select();
    }
    return true;
  }
  return false;
}
