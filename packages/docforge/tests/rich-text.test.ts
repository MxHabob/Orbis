import { describe, expect, it } from "bun:test";
import {
  applyStyleToSelection,
  normalizeTextRuns,
  runsToPlainText,
  syncRunsWithContent,
} from "../src/utils/rich-text";

describe("@docforge/core rich-text", () => {
  it("applies color to a middle variable selection without affecting surrounding text", () => {
    const content = "الترتيب: {{summary.rankText}} | التقدير: ممتاز";
    const varStart = content.indexOf("{{summary.rankText}}");
    const varEnd = varStart + "{{summary.rankText}}".length;

    const runs = applyStyleToSelection(content, undefined, varStart, varEnd, {
      color: "#b91c1c",
      fontWeight: "bold",
    });

    expect(runs).toEqual([
      { text: "الترتيب: " },
      { text: "{{summary.rankText}}", color: "#b91c1c", fontWeight: "bold" },
      { text: " | التقدير: ممتاز" },
    ]);
    expect(runsToPlainText(runs)).toBe(content);
  });

  it("merges adjacent spans when matching styles are applied", () => {
    const runs = applyStyleToSelection(
      "Hello World",
      [
        { text: "Hello ", color: "#ff0000" },
        { text: "World", color: "#000000" },
      ],
      6,
      11,
      { color: "#ff0000" },
    );

    expect(runs).toEqual([{ text: "Hello World", color: "#ff0000" }]);
  });

  it("preserves span styles when plain text is edited via syncRunsWithContent", () => {
    const initial = [
      { text: "الترتيب: " },
      { text: "{{summary.rankText}}", color: "#b91c1c", fontWeight: "bold" },
    ];
    const updated = syncRunsWithContent(
      initial,
      "الترتيب النهائي: {{summary.rankText}}",
    );

    expect(updated).toEqual([
      { text: "الترتيب النهائي: " },
      { text: "{{summary.rankText}}", color: "#b91c1c", fontWeight: "bold" },
    ]);
    expect(normalizeTextRuns("", updated)).toEqual(updated!);
  });
});
