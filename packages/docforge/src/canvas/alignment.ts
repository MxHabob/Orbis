// ═══════════════════════════════════════════════════════════════
// @docforge/core — Alignment & Distribution
// Algorithms for aligning and distributing selected elements.
// All calculations in document coordinates (mm).
// ═══════════════════════════════════════════════════════════════

import type { BoundingBox } from "./hit-testing";
import { roundMm } from "./mm-px-transform";

// ── Alignment ────────────────────────────────────────────────

export type AlignDirection =
  | "left"
  | "center"
  | "right"
  | "top"
  | "middle"
  | "bottom";

/** Result of an alignment calculation: node ID → new position */
export interface AlignmentResult {
  nodeId: string;
  newX: number;
  newY: number;
}

/**
 * Calculate new positions to align multiple nodes.
 *
 * @param nodes - Array of { id, bounds } for selected nodes
 * @param direction - Alignment direction
 * @param reference - Optional reference bounds (e.g., page bounds). If omitted, uses the combined bounds of selected nodes.
 * @returns Array of new positions for each node
 */
export function calcAlignment(
  nodes: { id: string; bounds: BoundingBox }[],
  direction: AlignDirection,
  reference?: BoundingBox,
): AlignmentResult[] {
  if (nodes.length === 0) return [];

  // Determine reference bounds
  const ref = reference ?? computeReferenceBounds(nodes);
  const results: AlignmentResult[] = [];

  for (const node of nodes) {
    const { bounds } = node;
    let newX = bounds.x;
    let newY = bounds.y;

    switch (direction) {
      case "left":
        newX = ref.x;
        break;
      case "center":
        newX = ref.x + (ref.width - bounds.width) / 2;
        break;
      case "right":
        newX = ref.x + ref.width - bounds.width;
        break;
      case "top":
        newY = ref.y;
        break;
      case "middle":
        newY = ref.y + (ref.height - bounds.height) / 2;
        break;
      case "bottom":
        newY = ref.y + ref.height - bounds.height;
        break;
    }

    results.push({
      nodeId: node.id,
      newX: roundMm(newX),
      newY: roundMm(newY),
    });
  }

  return results;
}

// ── Distribution ─────────────────────────────────────────────

export type DistributeDirection = "horizontal" | "vertical";

/**
 * Calculate new positions to distribute nodes evenly.
 * Requires at least 3 nodes to be meaningful.
 *
 * @param nodes - Array of { id, bounds } for selected nodes (must be ≥ 3)
 * @param direction - Distribution axis
 * @returns Array of new positions for each node
 */
export function calcDistribution(
  nodes: { id: string; bounds: BoundingBox }[],
  direction: DistributeDirection,
): AlignmentResult[] {
  if (nodes.length < 3)
    return nodes.map((n) => ({
      nodeId: n.id,
      newX: n.bounds.x,
      newY: n.bounds.y,
    }));

  const isHorizontal = direction === "horizontal";

  // Sort by position on the distribution axis
  const sorted = [...nodes].sort((a, b) =>
    isHorizontal ? a.bounds.x - b.bounds.x : a.bounds.y - b.bounds.y,
  );

  const first = sorted[0]!;
  const last = sorted[sorted.length - 1]!;

  if (isHorizontal) {
    const totalSpan = last.bounds.x + last.bounds.width - first.bounds.x;
    const totalNodeWidth = sorted.reduce((sum, n) => sum + n.bounds.width, 0);
    const gap = (totalSpan - totalNodeWidth) / (sorted.length - 1);

    let currentX = first.bounds.x;
    return sorted.map((node) => {
      const result: AlignmentResult = {
        nodeId: node.id,
        newX: roundMm(currentX),
        newY: node.bounds.y,
      };
      currentX += node.bounds.width + gap;
      return result;
    });
  } else {
    const totalSpan = last.bounds.y + last.bounds.height - first.bounds.y;
    const totalNodeHeight = sorted.reduce((sum, n) => sum + n.bounds.height, 0);
    const gap = (totalSpan - totalNodeHeight) / (sorted.length - 1);

    let currentY = first.bounds.y;
    return sorted.map((node) => {
      const result: AlignmentResult = {
        nodeId: node.id,
        newX: node.bounds.x,
        newY: roundMm(currentY),
      };
      currentY += node.bounds.height + gap;
      return result;
    });
  }
}

// ── Smart Snap Lines ─────────────────────────────────────────

/** A snap guide line shown during dragging */
export interface SnapLine {
  /** Axis of the snap line */
  axis: "horizontal" | "vertical";
  /** Position in mm on the perpendicular axis */
  position: number;
  /** Start point on the parallel axis (for rendering) */
  start: number;
  /** End point on the parallel axis (for rendering) */
  end: number;
  /** Type of snap source */
  type: "edge" | "center" | "guide" | "grid";
}

/** Snap result after snapping a moving element */
export interface SnapResult {
  /** Snapped X position in mm */
  x: number;
  /** Snapped Y position in mm */
  y: number;
  /** Active snap lines to render */
  snapLines: SnapLine[];
}

/**
 * Calculate snap positions for a moving element against other elements.
 *
 * @param movingBounds - The bounds of the element being moved
 * @param otherNodes - Bounds of other (stationary) nodes
 * @param pageBounds - Page content area bounds
 * @param snapThresholdMm - Distance threshold for snapping (default: 3mm)
 * @returns Snapped position and active snap lines
 */
interface SnapTarget {
  pos: number;
  type: SnapLine["type"];
  spanStart: number;
  spanEnd: number;
}

export function calcSmartSnap(
  movingBounds: BoundingBox,
  otherNodes: BoundingBox[],
  pageBounds: BoundingBox,
  snapThresholdMm = 3,
  gridSizeMm?: number,
): SnapResult {
  const snapLines: SnapLine[] = [];
  let snappedX = movingBounds.x;
  let snappedY = movingBounds.y;

  const movingLeft = movingBounds.x;
  const movingRight = movingBounds.x + movingBounds.width;
  const movingCenterX = movingBounds.x + movingBounds.width / 2;
  const movingTop = movingBounds.y;
  const movingBottom = movingBounds.y + movingBounds.height;
  const movingCenterY = movingBounds.y + movingBounds.height / 2;

  const vTargets: SnapTarget[] = [
    {
      pos: pageBounds.x,
      type: "guide",
      spanStart: pageBounds.y,
      spanEnd: pageBounds.y + pageBounds.height,
    },
    {
      pos: pageBounds.x + pageBounds.width,
      type: "guide",
      spanStart: pageBounds.y,
      spanEnd: pageBounds.y + pageBounds.height,
    },
    {
      pos: pageBounds.x + pageBounds.width / 2,
      type: "center",
      spanStart: pageBounds.y,
      spanEnd: pageBounds.y + pageBounds.height,
    },
  ];

  const hTargets: SnapTarget[] = [
    {
      pos: pageBounds.y,
      type: "guide",
      spanStart: pageBounds.x,
      spanEnd: pageBounds.x + pageBounds.width,
    },
    {
      pos: pageBounds.y + pageBounds.height,
      type: "guide",
      spanStart: pageBounds.x,
      spanEnd: pageBounds.x + pageBounds.width,
    },
    {
      pos: pageBounds.y + pageBounds.height / 2,
      type: "center",
      spanStart: pageBounds.x,
      spanEnd: pageBounds.x + pageBounds.width,
    },
  ];

  for (const b of otherNodes) {
    const vStart = Math.min(movingTop, b.y) - 3;
    const vEnd = Math.max(movingBottom, b.y + b.height) + 3;
    vTargets.push(
      { pos: b.x, type: "edge", spanStart: vStart, spanEnd: vEnd },
      { pos: b.x + b.width, type: "edge", spanStart: vStart, spanEnd: vEnd },
      {
        pos: b.x + b.width / 2,
        type: "center",
        spanStart: vStart,
        spanEnd: vEnd,
      },
    );

    const hStart = Math.min(movingLeft, b.x) - 3;
    const hEnd = Math.max(movingRight, b.x + b.width) + 3;
    hTargets.push(
      { pos: b.y, type: "edge", spanStart: hStart, spanEnd: hEnd },
      { pos: b.y + b.height, type: "edge", spanStart: hStart, spanEnd: hEnd },
      {
        pos: b.y + b.height / 2,
        type: "center",
        spanStart: hStart,
        spanEnd: hEnd,
      },
    );
  }

  // Find single closest vertical snap
  let bestVDist = snapThresholdMm;
  let bestVLine: SnapLine | null = null;
  const vRefs: Array<{ val: number; isCenter: boolean }> = [
    { val: movingLeft, isCenter: false },
    { val: movingRight, isCenter: false },
    { val: movingCenterX, isCenter: true },
  ];
  for (const target of vTargets) {
    for (const ref of vRefs) {
      const dist = Math.abs(ref.val - target.pos);
      if (dist < bestVDist) {
        bestVDist = dist;
        snappedX = movingBounds.x + (target.pos - ref.val);
        bestVLine = {
          axis: "vertical",
          position: target.pos,
          start: target.spanStart,
          end: target.spanEnd,
          type: ref.isCenter ? "center" : target.type,
        };
      }
    }
  }

  if (!bestVLine && gridSizeMm && gridSizeMm > 0) {
    const gridTarget = Math.round(movingLeft / gridSizeMm) * gridSizeMm;
    const gridThresh = Math.min(snapThresholdMm * 0.6, gridSizeMm * 0.4);
    if (Math.abs(movingLeft - gridTarget) < gridThresh) {
      snappedX = gridTarget;
      bestVLine = {
        axis: "vertical",
        position: gridTarget,
        start: Math.min(movingTop, pageBounds.y),
        end: Math.max(movingBottom, pageBounds.y + pageBounds.height),
        type: "grid",
      };
    }
  }

  // Find single closest horizontal snap
  let bestHDist = snapThresholdMm;
  let bestHLine: SnapLine | null = null;
  const hRefs: Array<{ val: number; isCenter: boolean }> = [
    { val: movingTop, isCenter: false },
    { val: movingBottom, isCenter: false },
    { val: movingCenterY, isCenter: true },
  ];
  for (const target of hTargets) {
    for (const ref of hRefs) {
      const dist = Math.abs(ref.val - target.pos);
      if (dist < bestHDist) {
        bestHDist = dist;
        snappedY = movingBounds.y + (target.pos - ref.val);
        bestHLine = {
          axis: "horizontal",
          position: target.pos,
          start: target.spanStart,
          end: target.spanEnd,
          type: ref.isCenter ? "center" : target.type,
        };
      }
    }
  }

  if (!bestHLine && gridSizeMm && gridSizeMm > 0) {
    const gridTarget = Math.round(movingTop / gridSizeMm) * gridSizeMm;
    const gridThresh = Math.min(snapThresholdMm * 0.6, gridSizeMm * 0.4);
    if (Math.abs(movingTop - gridTarget) < gridThresh) {
      snappedY = gridTarget;
      bestHLine = {
        axis: "horizontal",
        position: gridTarget,
        start: Math.min(movingLeft, pageBounds.x),
        end: Math.max(movingRight, pageBounds.x + pageBounds.width),
        type: "grid",
      };
    }
  }

  if (bestVLine) snapLines.push(bestVLine);
  if (bestHLine) snapLines.push(bestHLine);

  return {
    x: roundMm(snappedX),
    y: roundMm(snappedY),
    snapLines,
  };
}

/** Snap active resize edges against other elements, page bounds, or grid. */
export function calcSmartResizeSnap(
  bounds: BoundingBox,
  handle: string,
  otherNodes: BoundingBox[],
  pageBounds: BoundingBox,
  snapThresholdMm = 3,
  gridSizeMm?: number,
): BoundingBox & { snapLines: SnapLine[] } {
  let { x, y, width, height } = bounds;
  const snapLines: SnapLine[] = [];
  const minSize = 5;

  const snapEdge = (
    val: number,
    targets: SnapTarget[],
    axis: "vertical" | "horizontal",
    fallbackStart: number,
    fallbackEnd: number,
  ): { snapped: number; line: SnapLine | null } => {
    let bestDist = snapThresholdMm;
    let snapped = val;
    let line: SnapLine | null = null;
    for (const t of targets) {
      const d = Math.abs(val - t.pos);
      if (d < bestDist) {
        bestDist = d;
        snapped = t.pos;
        line = {
          axis,
          position: t.pos,
          start: t.spanStart,
          end: t.spanEnd,
          type: t.type,
        };
      }
    }
    if (!line && gridSizeMm && gridSizeMm > 0) {
      const gridTarget = Math.round(val / gridSizeMm) * gridSizeMm;
      const gridThresh = Math.min(snapThresholdMm * 0.6, gridSizeMm * 0.4);
      if (Math.abs(val - gridTarget) < gridThresh) {
        snapped = gridTarget;
        line = {
          axis,
          position: gridTarget,
          start: fallbackStart,
          end: fallbackEnd,
          type: "grid",
        };
      }
    }
    return { snapped, line };
  };

  if (handle.includes("left") || handle.includes("right")) {
    const vTargets: SnapTarget[] = [
      {
        pos: pageBounds.x,
        type: "guide",
        spanStart: pageBounds.y,
        spanEnd: pageBounds.y + pageBounds.height,
      },
      {
        pos: pageBounds.x + pageBounds.width,
        type: "guide",
        spanStart: pageBounds.y,
        spanEnd: pageBounds.y + pageBounds.height,
      },
      {
        pos: pageBounds.x + pageBounds.width / 2,
        type: "center",
        spanStart: pageBounds.y,
        spanEnd: pageBounds.y + pageBounds.height,
      },
    ];
    for (const b of otherNodes) {
      const s = Math.min(y, b.y) - 3;
      const e = Math.max(y + height, b.y + b.height) + 3;
      vTargets.push(
        { pos: b.x, type: "edge", spanStart: s, spanEnd: e },
        { pos: b.x + b.width, type: "edge", spanStart: s, spanEnd: e },
        { pos: b.x + b.width / 2, type: "center", spanStart: s, spanEnd: e },
      );
    }
    if (handle.includes("right")) {
      const res = snapEdge(
        x + width,
        vTargets,
        "vertical",
        pageBounds.y,
        pageBounds.y + pageBounds.height,
      );
      if (res.line && res.snapped - x >= minSize) {
        width = res.snapped - x;
        snapLines.push(res.line);
      }
    } else if (handle.includes("left")) {
      const rightEdge = x + width;
      const res = snapEdge(
        x,
        vTargets,
        "vertical",
        pageBounds.y,
        pageBounds.y + pageBounds.height,
      );
      if (res.line && rightEdge - res.snapped >= minSize) {
        x = res.snapped;
        width = rightEdge - x;
        snapLines.push(res.line);
      }
    }
  }

  if (handle.includes("top") || handle.includes("bottom")) {
    const hTargets: SnapTarget[] = [
      {
        pos: pageBounds.y,
        type: "guide",
        spanStart: pageBounds.x,
        spanEnd: pageBounds.x + pageBounds.width,
      },
      {
        pos: pageBounds.y + pageBounds.height,
        type: "guide",
        spanStart: pageBounds.x,
        spanEnd: pageBounds.x + pageBounds.width,
      },
      {
        pos: pageBounds.y + pageBounds.height / 2,
        type: "center",
        spanStart: pageBounds.x,
        spanEnd: pageBounds.x + pageBounds.width,
      },
    ];
    for (const b of otherNodes) {
      const s = Math.min(x, b.x) - 3;
      const e = Math.max(x + width, b.x + b.width) + 3;
      hTargets.push(
        { pos: b.y, type: "edge", spanStart: s, spanEnd: e },
        { pos: b.y + b.height, type: "edge", spanStart: s, spanEnd: e },
        { pos: b.y + b.height / 2, type: "center", spanStart: s, spanEnd: e },
      );
    }
    if (handle.includes("bottom")) {
      const res = snapEdge(
        y + height,
        hTargets,
        "horizontal",
        pageBounds.x,
        pageBounds.x + pageBounds.width,
      );
      if (res.line && res.snapped - y >= minSize) {
        height = res.snapped - y;
        snapLines.push(res.line);
      }
    } else if (handle.includes("top")) {
      const bottomEdge = y + height;
      const res = snapEdge(
        y,
        hTargets,
        "horizontal",
        pageBounds.x,
        pageBounds.x + pageBounds.width,
      );
      if (res.line && bottomEdge - res.snapped >= minSize) {
        y = res.snapped;
        height = bottomEdge - y;
        snapLines.push(res.line);
      }
    }
  }

  return {
    x: roundMm(x),
    y: roundMm(y),
    width: roundMm(Math.max(minSize, width)),
    height: roundMm(Math.max(minSize, height)),
    snapLines,
  };
}

// ── Helpers ──────────────────────────────────────────────────

function computeReferenceBounds(nodes: { bounds: BoundingBox }[]): BoundingBox {
  let minX = Infinity,
    minY = Infinity;
  let maxX = -Infinity,
    maxY = -Infinity;

  for (const { bounds } of nodes) {
    minX = Math.min(minX, bounds.x);
    minY = Math.min(minY, bounds.y);
    maxX = Math.max(maxX, bounds.x + bounds.width);
    maxY = Math.max(maxY, bounds.y + bounds.height);
  }

  return { x: minX, y: minY, width: maxX - minX, height: maxY - minY };
}
