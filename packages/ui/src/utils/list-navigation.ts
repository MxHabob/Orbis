/**
 * Shared keyboard navigation helpers for searchable dropdowns, comboboxes,
 * and command-style result lists.
 */

export interface ListKeydownOptions {
  /** Total number of navigable options currently rendered. */
  itemCount: number;
  /** Currently highlighted option index (0-based). */
  currentIndex: number;
  /** Current search query text (Escape clears non-empty queries first). */
  query?: string;
  /** Called with the next highlighted index on ArrowUp/ArrowDown/Home/End. */
  onHighlight: (nextIndex: number) => void;
  /** Called when Enter is pressed on a valid highlighted option. */
  onSelect: (index: number) => void;
  /** Called when Escape is pressed while `query` is non-empty. */
  onClearQuery?: () => void;
  /** Called when Escape is pressed with an empty query. */
  onClose?: () => void;
}

/**
 * Handles ArrowDown, ArrowUp, Home, End, Enter, and Escape for a searchable
 * option list without stealing DOM focus from the search input.
 * Returns `true` if the event was handled.
 */
export function handleListSearchKeydown(
  event: KeyboardEvent,
  options: ListKeydownOptions,
): boolean {
  if (event.isComposing) return false;

  const {
    itemCount,
    currentIndex,
    query = "",
    onHighlight,
    onSelect,
    onClearQuery,
    onClose,
  } = options;

  if (event.key === "ArrowDown") {
    if (itemCount <= 0) return false;
    event.preventDefault();
    onHighlight((currentIndex + 1) % itemCount);
    return true;
  }

  if (event.key === "ArrowUp") {
    if (itemCount <= 0) return false;
    event.preventDefault();
    onHighlight((currentIndex - 1 + itemCount) % itemCount);
    return true;
  }

  if (event.key === "Home") {
    if (itemCount <= 0) return false;
    event.preventDefault();
    onHighlight(0);
    return true;
  }

  if (event.key === "End") {
    if (itemCount <= 0) return false;
    event.preventDefault();
    onHighlight(itemCount - 1);
    return true;
  }

  if (event.key === "Enter") {
    if (itemCount <= 0 || currentIndex < 0 || currentIndex >= itemCount) {
      return false;
    }
    event.preventDefault();
    onSelect(currentIndex);
    return true;
  }

  if (event.key === "Escape") {
    if (query && onClearQuery) {
      event.preventDefault();
      event.stopPropagation();
      onClearQuery();
      return true;
    }
    if (onClose) {
      event.preventDefault();
      onClose();
      return true;
    }
  }

  return false;
}

/**
 * Scrolls the option element with the given DOM id into view on the next frame.
 */
export function scrollListOptionIntoView(
  elementId: string | null | undefined,
): void {
  if (!elementId || typeof document === "undefined") return;
  requestAnimationFrame(() => {
    document.getElementById(elementId)?.scrollIntoView({ block: "nearest" });
  });
}
