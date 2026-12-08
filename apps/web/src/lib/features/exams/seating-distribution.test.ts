import { describe, expect, it } from "bun:test";
import { orderCandidatesForSeating } from "./seating-distribution";

const makeCandidates = (section: string, count: number) =>
  Array.from({ length: count }, (_, idx) => ({
    student_id: `${section}-${idx + 1}`,
    section_id: section,
  }));

describe("orderCandidatesForSeating", () => {
  it("interleaves one student per section in round-robin", () => {
    const input = [...makeCandidates("A", 3), ...makeCandidates("B", 2)];
    const result = orderCandidatesForSeating(input, "interleaved");
    expect(result.map((c) => c.student_id)).toEqual([
      "A-1",
      "B-1",
      "A-2",
      "B-2",
      "A-3",
    ]);
  });

  it("mixes batches of N students per section (e.g. 10 from A then 10 from B)", () => {
    const input = [...makeCandidates("A", 12), ...makeCandidates("B", 11)];
    const result = orderCandidatesForSeating(input, "mixed_batch", 10);
    expect(result.slice(0, 10).every((c) => c.section_id === "A")).toBe(true);
    expect(result.slice(10, 20).every((c) => c.section_id === "B")).toBe(true);
    expect(result.slice(20).map((c) => c.student_id)).toEqual([
      "A-11",
      "A-12",
      "B-11",
    ]);
  });

  it("keeps sections sequential when requested", () => {
    const input = [
      { student_id: "A-1", section_id: "A" },
      { student_id: "B-1", section_id: "B" },
      { student_id: "A-2", section_id: "A" },
    ];
    const result = orderCandidatesForSeating(input, "sequential");
    expect(result.map((c) => c.student_id)).toEqual(["A-1", "A-2", "B-1"]);
  });
});
