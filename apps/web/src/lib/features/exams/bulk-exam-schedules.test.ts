import { expect, test } from "bun:test";
import {
  validateBulkExamSchedules,
  type BulkExamScheduleRow,
} from "./bulk-exam-schedules";

const row = (
  section_subject_id: string,
  exam_date: string,
  start_time = "08:00",
  end_time = "10:00",
): BulkExamScheduleRow => ({
  section_subject_id,
  exam_date,
  start_time,
  end_time,
});

test("bulk exam review rejects overlapping tests in one section and allows parallel sections", () => {
  const sections = new Map([
    ["math-a", "a"],
    ["arabic-a", "a"],
    ["math-b", "b"],
  ]);
  const errors = validateBulkExamSchedules(
    [
      row("math-a", "2026-12-10"),
      row("arabic-a", "2026-12-10", "09:00", "11:00"),
      row("math-b", "2026-12-10"),
    ],
    sections,
    [],
    "2026-12-10",
    "2026-12-12",
  );
  expect(errors).toEqual({ "arabic-a": "overlap" });
});

test("bulk exam review rejects an existing offering and dates outside the session", () => {
  const sections = new Map([
    ["math-a", "a"],
    ["arabic-a", "a"],
  ]);
  expect(
    validateBulkExamSchedules(
      [row("math-a", "2026-12-10"), row("arabic-a", "2026-12-13")],
      sections,
      [row("math-a", "2026-12-10")],
      "2026-12-10",
      "2026-12-12",
    ),
  ).toEqual({ "math-a": "duplicate", "arabic-a": "date" });
});

test("bulk exam review rejects invalid clock values", () => {
  const sections = new Map([["math-a", "a"]]);
  expect(
    validateBulkExamSchedules(
      [row("math-a", "2026-12-10", "25:00", "26:00")],
      sections,
      [],
      "2026-12-10",
      "2026-12-12",
    ),
  ).toEqual({ "math-a": "time" });
});
