import type { VirtualWindow } from "../types";

export function visibleWindow(
  scroll: number,
  viewport: number,
  itemSize: number,
  total: number,
  overscan = 8,
): VirtualWindow {
  if (itemSize <= 0 || total <= 0 || viewport < 0) {
    return { start: 0, end: 0, offset: 0, count: 0 };
  }
  const maxScroll = Math.max(0, total * itemSize - viewport);
  const rawStart = Math.min(
    total - 1,
    Math.floor(Math.max(0, Math.min(scroll, maxScroll)) / itemSize),
  );
  const visible = Math.ceil(viewport / itemSize) + 1;
  const start = Math.max(0, rawStart - overscan);
  const end = Math.min(total, rawStart + visible + overscan);
  return {
    start,
    end,
    offset: start * itemSize,
    count: Math.max(0, end - start),
  };
}

/**
 * Compute a stepped virtual row window with hysteresis so normal scrolling
 * keeps existing DOM rows mounted across multiple scroll steps while preserving
 * a full overscan buffer above and below the viewport.
 */
export function steppedVisibleWindow(
  scroll: number,
  viewport: number,
  itemSize: number,
  total: number,
  overscan = 12,
  step = 6,
): VirtualWindow {
  if (itemSize <= 0 || total <= 0 || viewport < 0) {
    return { start: 0, end: 0, offset: 0, count: 0 };
  }
  const safeOverscan = Math.max(0, Math.floor(overscan));
  const safeStep = Math.max(1, Math.min(safeOverscan || 1, Math.floor(step)));
  const maxScroll = Math.max(0, total * itemSize - viewport);
  const rawStart = Math.min(
    total - 1,
    Math.floor(Math.max(0, Math.min(scroll, maxScroll)) / itemSize),
  );
  const visible = Math.ceil(viewport / itemSize) + 1;
  const anchorStart = Math.floor(rawStart / safeStep) * safeStep;
  const start = Math.max(0, anchorStart - safeOverscan);
  const end = Math.min(total, anchorStart + visible + safeStep + safeOverscan);
  return {
    start,
    end,
    offset: start * itemSize,
    count: Math.max(0, end - start),
  };
}

export function visibleVariableWindow(
  scroll: number,
  viewport: number,
  itemSizes: readonly number[],
  overscan = 4,
): VirtualWindow {
  const total = itemSizes.length;
  if (total === 0 || viewport < 0) {
    return { start: 0, end: 0, offset: 0, count: 0 };
  }

  const scrollStart = Math.max(0, scroll);
  const scrollEnd = scrollStart + viewport;
  let firstVisible = 0;
  let visibleOffset = 0;
  while (
    firstVisible < total - 1 &&
    visibleOffset + Math.max(0, itemSizes[firstVisible]!) <= scrollStart
  ) {
    visibleOffset += Math.max(0, itemSizes[firstVisible]!);
    firstVisible++;
  }

  const buffer = Math.max(0, Math.floor(overscan));
  const start = Math.max(0, firstVisible - buffer);
  let offset = 0;
  for (let index = 0; index < start; index++) {
    offset += Math.max(0, itemSizes[index]!);
  }

  let end = firstVisible;
  let endOffset = visibleOffset;
  while (end < total && (endOffset < scrollEnd || end === firstVisible)) {
    endOffset += Math.max(0, itemSizes[end]!);
    end++;
  }
  end = Math.min(total, end + buffer);
  return { start, end, offset, count: end - start };
}

/** Find a window in a cumulative offset array with one trailing total-width entry. */
export function visibleOffsetWindow(
  scroll: number,
  viewport: number,
  offsets: readonly number[],
  overscan = 4,
): VirtualWindow {
  const total = offsets.length - 1;
  if (total <= 0 || viewport < 0)
    return { start: 0, end: 0, offset: 0, count: 0 };

  function bound(value: number, inclusive: boolean): number {
    let low = 1;
    let high = total;
    while (low < high) {
      const middle = (low + high) >>> 1;
      const offset = offsets[middle]!;
      if (offset < value || (inclusive && offset === value)) low = middle + 1;
      else high = middle;
    }
    return low;
  }

  const left = Math.max(0, scroll);
  const first = bound(left, true) - 1;
  const afterLast = Math.max(first + 1, bound(left + viewport, false));
  const buffer = Math.max(0, Math.floor(overscan));
  const start = Math.max(0, first - buffer);
  const end = Math.min(total, afterLast + buffer);
  return { start, end, offset: offsets[start]!, count: end - start };
}

/** Keep the entire viewport covered until the next horizontal scroll step. */
export function steppedOffsetWindow(
  anchor: number,
  viewport: number,
  offsets: readonly number[],
  step: number,
): VirtualWindow {
  const start = Math.max(0, anchor - step);
  const end = anchor + viewport + step * 2;
  return visibleOffsetWindow(start, end - start, offsets, 2);
}

export function totalSize(count: number, itemSize: number): number {
  return Math.max(0, count) * Math.max(0, itemSize);
}

export function indexFromOffset(
  scroll: number,
  itemSize: number,
  total: number,
): number {
  if (itemSize <= 0 || total <= 0) return 0;
  return Math.min(total - 1, Math.max(0, Math.floor(scroll / itemSize)));
}

export function scrollForColumn({
  columnStart,
  columnWidth,
  viewportWidth,
  frozenWidth,
  scrollLeft,
  rtl,
}: {
  columnStart: number;
  columnWidth: number;
  viewportWidth: number;
  frozenWidth: number;
  scrollLeft: number;
  rtl: boolean;
}): number {
  const scrolled = Math.abs(scrollLeft);
  const columnEnd = columnStart + columnWidth;
  const viewportEnd = scrolled + viewportWidth;
  if (columnStart >= scrolled + frozenWidth && columnEnd <= viewportEnd)
    return scrollLeft;

  const next =
    columnStart < scrolled + frozenWidth ||
    columnWidth > viewportWidth - frozenWidth
      ? columnStart - frozenWidth
      : columnEnd - viewportWidth;
  return Math.max(0, next) * (rtl ? -1 : 1);
}

/** Keep the largest leading set of pinned columns that leaves room to scroll. */
export function countFrozenColumns(
  widths: readonly number[],
  viewport: number,
): number {
  let remaining = viewport - 96;
  let count = 0;
  for (const width of widths) {
    if (width > remaining) break;
    remaining -= width;
    count++;
  }
  return count;
}

/** Scale row overscan with viewport height while preserving a smooth minimum buffer. */
export function resolveRowOverscan(
  viewportHeight: number,
  itemSize: number,
  minOverscan = 8,
): number {
  if (itemSize <= 0 || viewportHeight <= 0) return minOverscan;
  return Math.min(
    24,
    Math.max(minOverscan, Math.ceil(viewportHeight / itemSize)),
  );
}
