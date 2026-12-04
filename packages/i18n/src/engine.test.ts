import { expect, test } from "bun:test";
import {
  flattenMessages,
  formatMessage,
  loadDomainPack,
  mergeDictionaries,
  parseLanguagePack,
  toStoredPack,
} from "./index";

test("flattenMessages flattens nested keys and preserves plural objects", () => {
  const flat = flattenMessages({
    common: {
      save: "حفظ",
      students: {
        zero: "لا يوجد طلاب",
        one: "طالب واحد",
        two: "طالبان",
        few: "{count} طلاب",
        many: "{count} طالباً",
        other: "{count} طالب",
      },
    },
  });

  expect(flat["common.save"]).toBe("حفظ");
  expect(typeof flat["common.students"]).toBe("object");
});

test("formatMessage resolves Arabic 6-form plurals and fallback keys", () => {
  const base = flattenMessages({
    save: "Save",
    cancel: "Cancel",
  });
  const ar = flattenMessages({
    save: "حفظ",
    students: {
      zero: "لا يوجد طلاب",
      one: "طالب واحد",
      two: "طالبان",
      few: "{count} طلاب",
      many: "{count} طالباً",
      other: "{count} طالب",
    },
  });

  expect(formatMessage(ar, "save", undefined, "ar", base)).toBe("حفظ");
  expect(formatMessage(ar, "cancel", undefined, "ar", base)).toBe("Cancel");
  expect(formatMessage(ar, "students", { count: 0 }, "ar")).toBe(
    "لا يوجد طلاب",
  );
  expect(formatMessage(ar, "students", { count: 1 }, "ar")).toBe("طالب واحد");
  expect(formatMessage(ar, "students", { count: 2 }, "ar")).toBe("طالبان");
  expect(formatMessage(ar, "students", { count: 5 }, "ar")).toBe("5 طلاب");
  expect(formatMessage(ar, "students", { count: 15 }, "ar")).toBe("15 طالباً");
});

test("mergeDictionaries applies overrides with O(1) flat output", () => {
  const merged = mergeDictionaries(
    { a: "1", b: "2" },
    { b: "2-pack", c: "3" },
    { c: "3-override" },
  );
  expect(merged).toEqual({ a: "1", b: "2-pack", c: "3-override" });
});

test("parseLanguagePack validates manifest and converts to StoredLanguagePack", () => {
  const pack = parseLanguagePack({
    manifest: {
      code: "fr",
      name: "French",
      nativeName: "Français",
      dir: "ltr",
      version: "1.0.0",
    },
    messages: {
      common_save: "Enregistrer",
    },
  });

  const stored = toStoredPack(pack, "local");
  expect(stored.manifest.code).toBe("fr");
  expect(stored.flatMessages.common_save).toBe("Enregistrer");
  expect(stored.source).toBe("local");
});

test("loadDomainPack lazy-loads individual domain chunks", async () => {
  const examsAr = await loadDomainPack("ar", "exams");
  expect(Object.keys(examsAr).length).toBeGreaterThan(0);
});
