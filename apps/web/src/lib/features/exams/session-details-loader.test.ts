import { expect, test } from "bun:test";
import type { EnrollmentDto } from "$lib/api";
import {
  collectPages,
  selectEffectiveEnrollments,
} from "./session-details-loader";

test("control room loads every page when the server caps each page at 100", async () => {
  const requested: number[] = [];
  const rows = Array.from({ length: 225 }, (_, index) => ({
    id: `candidate-${index}`,
  }));
  const result = await collectPages(
    async (page, size) => {
      requested.push(page);
      expect(size).toBe(100);
      return {
        items: rows.slice((page - 1) * size, page * size),
        totalPages: 3,
      };
    },
    (row) => row.id,
  );
  expect(result).toHaveLength(225);
  expect(requested).toEqual([1, 2, 3]);
});

test("control room rejects a repeated page instead of silently truncating the roster", async () => {
  const first = Array.from({ length: 100 }, (_, index) => ({ id: `${index}` }));
  await expect(
    collectPages(
      async () => ({ items: first }),
      (row) => row.id,
    ),
  ).rejects.toThrow("repeated page");
});

test("annual enrollment supplies a monthly exam unless a nearer enrollment overrides it", () => {
  const annual = {
    id: "annual",
    student_id: "student-1",
    period_id: "year",
    section_id: "section-a",
    status: "active",
    updated_at: "2026-08-01T00:00:00Z",
  } as EnrollmentDto;
  expect(
    selectEffectiveEnrollments(
      [annual],
      ["month", "term", "year"],
      ["section-a"],
    ),
  ).toEqual([annual]);
  const transferred = {
    ...annual,
    id: "monthly-transfer",
    period_id: "month",
    section_id: "section-b",
    updated_at: "2026-12-01T00:00:00Z",
  };
  expect(
    selectEffectiveEnrollments(
      [annual, transferred],
      ["month", "term", "year"],
      ["section-a"],
    ),
  ).toEqual([]);
  const withdrawn = {
    ...transferred,
    section_id: "section-a",
    status: "withdrawn",
  };
  expect(
    selectEffectiveEnrollments(
      [annual, withdrawn],
      ["month", "term", "year"],
      ["section-a"],
    ),
  ).toEqual([]);
});
