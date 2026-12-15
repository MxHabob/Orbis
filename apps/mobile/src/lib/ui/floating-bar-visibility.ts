/**
 * @module @orbis/mobile/lib/ui/floating-bar-visibility
 *
 * Lightweight pub-sub for FloatingTabBar scroll-driven visibility.
 * Slides the bar out smoothly when scrolling down and restores it on scroll up.
 */

type Listener = (visible: boolean) => void;

let isVisible = true;
let lastOffsetY = 0;
const listeners = new Set<Listener>();

function emit(next: boolean) {
  if (isVisible === next) return;
  isVisible = next;
  listeners.forEach((listener) => listener(next));
}

export function reportFloatingBarScroll(offsetY: number) {
  const y = Math.max(0, offsetY);
  const delta = y - lastOffsetY;

  if (y <= 16) {
    emit(true);
  } else if (y > 28 && delta > 6) {
    emit(false);
  } else if (delta < -6) {
    emit(true);
  }

  lastOffsetY = y;
}

export function resetFloatingBarVisibility() {
  lastOffsetY = 0;
  emit(true);
}

export function getFloatingBarVisibility(): boolean {
  return isVisible;
}

export function subscribeFloatingBarVisibility(listener: Listener): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
