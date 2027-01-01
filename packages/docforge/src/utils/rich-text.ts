import type { TextSpan } from "../model/nodes";

export type TextSpanStylePatch = Partial<Omit<TextSpan, "text">>;

/** Return normalized spans from either `runs` or plain `content`. */
export function normalizeTextRuns(content: string, runs?: TextSpan[]): TextSpan[] {
  if (runs && runs.length > 0) {
    return runs.map((r) => ({ ...r }));
  }
  return [{ text: content ?? "" }];
}

/** Flatten spans into plain text. */
export function runsToPlainText(runs: TextSpan[]): string {
  return runs.map((r) => r.text).join("");
}

function sameSpanStyle(a: TextSpan, b: TextSpan): boolean {
  return (
    a.color === b.color &&
    a.fontWeight === b.fontWeight &&
    a.fontStyle === b.fontStyle &&
    a.textDecoration === b.textDecoration &&
    a.fontSize === b.fontSize &&
    a.backgroundColor === b.backgroundColor
  );
}

/** Merge consecutive spans that share identical styling and drop empty spans (unless it's the sole span). */
export function mergeAdjacentRuns(runs: TextSpan[]): TextSpan[] {
  const nonEmpty = runs.filter((r) => r.text.length > 0);
  if (nonEmpty.length === 0) return [{ text: "" }];

  const merged: TextSpan[] = [];
  for (const span of nonEmpty) {
    const prev = merged[merged.length - 1];
    if (prev && sameSpanStyle(prev, span)) {
      prev.text += span.text;
    } else {
      merged.push({ ...span });
    }
  }
  return merged;
}

/**
 * Apply a style patch to a character range `[start, end)` across `runs` (or `content`).
 * Splits boundary spans cleanly and merges adjacent identical spans.
 */
export function applyStyleToSelection(
  content: string,
  runs: TextSpan[] | undefined,
  start: number,
  end: number,
  patch: TextSpanStylePatch,
): TextSpan[] {
  const baseRuns = normalizeTextRuns(content, runs);
  const totalLen = runsToPlainText(baseRuns).length;
  const selStart = Math.max(0, Math.min(start, end, totalLen));
  const selEnd = Math.max(selStart, Math.min(Math.max(start, end), totalLen));

  if (selStart === selEnd) {
    return mergeAdjacentRuns(baseRuns);
  }

  const next: TextSpan[] = [];
  let cursor = 0;

  for (const span of baseRuns) {
    const spanStart = cursor;
    const spanEnd = cursor + span.text.length;
    cursor = spanEnd;

    if (spanEnd <= selStart || spanStart >= selEnd) {
      next.push({ ...span });
      continue;
    }

    const beforeLen = Math.max(0, selStart - spanStart);
    const afterStart = Math.min(span.text.length, selEnd - spanStart);

    if (beforeLen > 0) {
      next.push({ ...span, text: span.text.slice(0, beforeLen) });
    }
    const midText = span.text.slice(beforeLen, afterStart);
    if (midText.length > 0) {
      next.push({ ...span, ...patch, text: midText });
    }
    if (afterStart < span.text.length) {
      next.push({ ...span, text: span.text.slice(afterStart) });
    }
  }

  return mergeAdjacentRuns(next);
}

/**
 * Keep existing `runs` styling synchronized when plain text is edited in a textarea.
 * Adjusts the single changed slice between common prefix and common suffix.
 */
export function syncRunsWithContent(
  runs: TextSpan[] | undefined,
  newContent: string,
): TextSpan[] | undefined {
  if (!runs || runs.length === 0) return undefined;
  const oldContent = runsToPlainText(runs);
  if (oldContent === newContent) return runs;

  let prefix = 0;
  const minLen = Math.min(oldContent.length, newContent.length);
  while (prefix < minLen && oldContent[prefix] === newContent[prefix]) {
    prefix++;
  }

  let suffix = 0;
  while (
    suffix < minLen - prefix &&
    oldContent[oldContent.length - 1 - suffix] ===
      newContent[newContent.length - 1 - suffix]
  ) {
    suffix++;
  }

  const oldMidEnd = oldContent.length - suffix;
  const inserted = newContent.slice(prefix, newContent.length - suffix);

  const next: TextSpan[] = [];
  let cursor = 0;
  let insertedDone = false;

  for (const span of runs) {
    const spanStart = cursor;
    const spanEnd = cursor + span.text.length;
    cursor = spanEnd;

    if (spanEnd < prefix || (spanEnd === prefix && insertedDone)) {
      next.push({ ...span });
      continue;
    }

    if (spanStart >= oldMidEnd) {
      if (!insertedDone) {
        if (inserted.length > 0) {
          next.push({ ...span, text: inserted });
        }
        insertedDone = true;
      }
      next.push({ ...span });
      continue;
    }

    const before = spanStart < prefix ? span.text.slice(0, prefix - spanStart) : "";
    const after = spanEnd > oldMidEnd ? span.text.slice(oldMidEnd - spanStart) : "";
    const mid = !insertedDone ? inserted : "";
    insertedDone = true;

    const combined = before + mid + after;
    if (combined.length > 0) {
      next.push({ ...span, text: combined });
    }
  }

  if (!insertedDone && inserted.length > 0) {
    const lastStyle = runs[runs.length - 1] ?? { text: "" };
    next.push({ ...lastStyle, text: inserted });
  }

  return mergeAdjacentRuns(next);
}
