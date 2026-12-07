import type { ActiveCellEvent, CellEditEvent } from "@orbis/svelte-grid";
import { a11yAnnouncer } from "$lib/core/a11y/announcer.svelte";
import { speechEngine } from "$lib/core/a11y/speech-engine.svelte";

/**
 * Decoupled adapter bridging semantic events from OrbisGrid (used in ExamControl,
 * ResultsReview, etc.) to A11yAnnouncer and optional SpeechEngine without putting
 * any TTS logic inside `@orbis/svelte-grid`.
 */
export function handleGridActiveCellSpeech(
  event: ActiveCellEvent,
  options?: { rowLabelKey?: string },
): void {
  if (!speechEngine.readOnCellFocus) return;
  if (!speechEngine.shouldSpeakFor("table")) return;

  const colHeader = String(
    event.column.header || event.column.name || event.column.id || "",
  );
  const valStr =
    event.value !== undefined && event.value !== null && event.value !== ""
      ? String(event.value)
      : "";
  const rowLabel = options?.rowLabelKey
    ? String(event.row[options.rowLabelKey] ?? "")
    : String(event.row.student_name ?? event.row.name ?? "");

  const text =
    speechEngine.tableDetail === "value_only"
      ? valStr
      : [rowLabel, colHeader, valStr].filter(Boolean).join("، ");

  if (!text) return;
  speechEngine.speak("table", text, {
    priority: "interrupt",
    debounceMs: 75,
    dedupeKey: `focus:${event.rowIndex}:${event.colIndex}:${valStr}`,
  });
}

export function handleGridCellEditSpeech(
  event: CellEditEvent,
  options?: { rowLabelKey?: string },
): void {
  const colHeader = String(event.prop || event.columnId || "");
  const valStr =
    event.newValue !== undefined &&
    event.newValue !== null &&
    event.newValue !== ""
      ? String(event.newValue)
      : "";

  if (!valStr) return;

  // Always update semantic ARIA live region for screen readers
  const rowLabel = options?.rowLabelKey
    ? String(event.row[options.rowLabelKey] ?? "")
    : String(event.row.student_name ?? event.row.name ?? "");
  a11yAnnouncer.announce(
    [rowLabel, colHeader, valStr].filter(Boolean).join(" — "),
    "polite",
  );

  if (!speechEngine.readOnEditCommit) return;
  if (!speechEngine.shouldSpeakFor("table")) return;

  const speechText =
    speechEngine.tableDetail === "value_only"
      ? valStr
      : [rowLabel, colHeader, valStr].filter(Boolean).join("، ");

  speechEngine.speak("table", speechText, {
    priority: "interrupt",
    debounceMs: 0,
    dedupeKey: `edit:${event.rowIndex}:${event.columnId}:${valStr}`,
  });
}
