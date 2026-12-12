import { describe, expect, test } from "bun:test";
import {
  DEFAULT_FONT_FAMILY,
  SUPPORTED_FONT_FAMILIES,
  resolveSupportedFontFamily,
} from "../src/fonts";
import {
  applyColumnResizeDelta,
  computeTableColumnDividers,
  computeTableColumnPositions,
  createDynamicSlotColumn,
  distributeColumnWidthsEqual,
  expandDynamicSlotsForCanvas,
  resolveCellAlignment,
  resolveTableColumnWidths,
  summarizeColumnWidths,
} from "../src/table";
import type { TableColumn } from "../src/model";

describe("@docforge/core fonts", () => {
  test("exposes only engine-embedded fonts", () => {
    expect(SUPPORTED_FONT_FAMILIES.map((f) => f.value)).toEqual([
      "Noto Sans Arabic",
      "DejaVu Sans",
    ]);
    expect(DEFAULT_FONT_FAMILY).toBe("Noto Sans Arabic");
  });

  test("resolves legacy/unsupported fonts to Noto Sans Arabic", () => {
    expect(resolveSupportedFontFamily("Amiri")).toBe("Noto Sans Arabic");
    expect(resolveSupportedFontFamily("IBM Plex Sans Arabic")).toBe(
      "Noto Sans Arabic",
    );
    expect(resolveSupportedFontFamily("DejaVuSans")).toBe("DejaVu Sans");
    expect(resolveSupportedFontFamily("DejaVu Sans")).toBe("DejaVu Sans");
  });
});

describe("@docforge/core table", () => {
  const sampleCols: TableColumn[] = [
    {
      header: "#",
      headerAr: "م",
      field: "index",
      width: "10%",
      isVisible: true,
    },
    { header: "Name", headerAr: "اسم الطالب", field: "name", isVisible: true },
    {
      header: "Total",
      headerAr: "المجموع",
      field: "total",
      width: "20%",
      isVisible: true,
    },
  ];

  test("resolves mixed percentage and auto column widths to exact table width", () => {
    const widths = resolveTableColumnWidths(sampleCols, 1000);
    expect(widths).toEqual([100, 700, 200]);
  });

  test("positions columns right-to-left in RTL and left-to-right in LTR", () => {
    const rtl = computeTableColumnPositions(sampleCols, 1000, true);
    expect(rtl.map((c) => [c.col.field, c.x, c.width])).toEqual([
      ["index", 900, 100],
      ["name", 200, 700],
      ["total", 0, 200],
    ]);

    const ltr = computeTableColumnPositions(sampleCols, 1000, false);
    expect(ltr.map((c) => [c.col.field, c.x, c.width])).toEqual([
      ["index", 0, 100],
      ["name", 100, 700],
      ["total", 800, 200],
    ]);
  });

  test("computes RTL dividers and applies resize delta cleanly", () => {
    const dividers = computeTableColumnDividers(sampleCols, 50, 1000, true);
    expect(dividers).toHaveLength(2);
    expect(dividers[0]!.x).toBe(950);
    expect(dividers[0]!.rightOrigIdx).toBe(0);
    expect(dividers[0]!.leftOrigIdx).toBe(1);

    const resized = applyColumnResizeDelta(sampleCols, dividers[0]!, -50, 1000);
    expect(resized.columns[0]!.width).toBe("15%");
    expect(resized.columns[1]!.width).toBe("65%");
  });

  test("distributes widths equally and summarizes fixed vs auto", () => {
    expect(summarizeColumnWidths(sampleCols)).toEqual({
      fixedPct: 30,
      autoCount: 1,
    });
    const equal = distributeColumnWidthsEqual(sampleCols);
    expect(equal.map((c) => c.width)).toEqual(["33.3%", "33.3%", "33.3%"]);
  });

  test("resolves physical and logical alignments accurately in RTL and LTR", () => {
    expect(resolveCellAlignment("right", true).textAlign).toBe("right");
    expect(resolveCellAlignment("left", true).textAlign).toBe("left");
    expect(resolveCellAlignment("start", true).textAlign).toBe("right");
    expect(resolveCellAlignment("end", true).textAlign).toBe("left");
    expect(resolveCellAlignment("start", false).textAlign).toBe("left");
    expect(resolveCellAlignment("end", false).textAlign).toBe("right");
  });

  test("expands dynamic-slot columns into generic placeholders dividing width budget", () => {
    const cols: TableColumn[] = [
      { header: "#", field: "index", width: "5%", isVisible: true },
      createDynamicSlotColumn({ width: "40%", previewCount: 4 }),
      { header: "Notes", field: "notes", isVisible: true },
    ];
    const expanded = expandDynamicSlotsForCanvas(cols, true);
    expect(expanded).toHaveLength(6);
    expect(expanded[1]!.headerAr).toBe("عمود 1");
    expect(expanded[1]!.width).toBe("10%");
    expect(expanded[1]!.isDynamicSlotPlaceholder).toBe(true);
    expect(expanded[4]!.headerAr).toBe("عمود 4");
    expect(expanded[5]!.field).toBe("notes");
  });
});
