export type SeatingDistributionMode =
  | "interleaved"
  | "mixed_batch"
  | "sequential";

export type SeatingFillMode = "balanced" | "sequential";

export interface SeatingCandidateInput {
  student_id: string;
  section_id: string | null;
}

/**
 * Orders exam candidates for seating generation across sections.
 * - "sequential": keeps candidates grouped by section.
 * - "interleaved": takes 1 candidate from each section in round-robin.
 * - "mixed_batch": takes `batchSize` candidates (e.g. 10) from each section in round-robin.
 */
export function orderCandidatesForSeating<T extends SeatingCandidateInput>(
  candidates: T[],
  mode: SeatingDistributionMode,
  batchSize = 10,
): T[] {
  if (candidates.length <= 1) return [...candidates];

  const groups = new Map<string, T[]>();
  for (const candidate of candidates) {
    const key = candidate.section_id ?? "__none__";
    const list = groups.get(key);
    if (list) list.push(candidate);
    else groups.set(key, [candidate]);
  }

  const buckets = [...groups.values()];
  if (mode === "sequential" || buckets.length <= 1) {
    return buckets.flat();
  }

  const step = mode === "interleaved" ? 1 : Math.max(1, Math.floor(batchSize));
  const offsets = new Array<number>(buckets.length).fill(0);
  const ordered: T[] = [];

  while (ordered.length < candidates.length) {
    let progressed = false;
    for (let i = 0; i < buckets.length; i += 1) {
      const bucket = buckets[i];
      const start = offsets[i];
      if (start >= bucket.length) continue;
      const end = Math.min(bucket.length, start + step);
      for (let idx = start; idx < end; idx += 1) {
        ordered.push(bucket[idx]);
      }
      offsets[i] = end;
      progressed = true;
    }
    if (!progressed) break;
  }

  return ordered;
}
