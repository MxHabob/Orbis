import { describe, expect, test } from "bun:test";
import { academicDictionaryPack } from "./dictionaries/academic";
import { createTranslationEngine } from "./engine";
import { suggestPhoneticTransliteration } from "./transliteration";
import type { DictionaryPack } from "./types";

describe("offline translation engine", () => {
  const engine = createTranslationEngine([academicDictionaryPack]);

  test("translates known Arabic academic terms", () => {
    expect(
      engine.suggest({
        text: "قاعة العلوم",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toEqual({
      status: "suggestion",
      text: "Science Room",
      method: "dictionary",
      approximate: false,
    });
  });

  test("translates known English terms in reverse", () => {
    expect(
      engine.suggest({
        text: "Academic Year",
        sourceLanguage: "en",
        kind: "label",
      }),
    ).toMatchObject({ status: "suggestion", text: "السنة الدراسية" });
  });

  test("prefers the longest phrase and preserves punctuation and numbers", () => {
    expect(
      engine.suggest({
        text: "الفصل الدراسي 2!",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({ status: "suggestion", text: "Class 2!" });
  });

  test("does not phoneticize unknown Arabic labels into garbled Latin", () => {
    expect(
      engine.suggest({
        text: "قاعة الكواكب",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toEqual({
      status: "unavailable",
      reason: "unknown-term",
    });
  });

  test("does not phoneticize unknown English labels into Arabic", () => {
    expect(
      engine.suggest({
        text: "Orbis Hall",
        sourceLanguage: "en",
        kind: "label",
      }),
    ).toEqual({
      status: "unavailable",
      reason: "unknown-term",
    });
  });

  test("combines dictionary terms with known names in Arabic labels", () => {
    expect(
      engine.suggest({
        text: "مدرسة محمد",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "School Mohammed",
      method: "dictionary",
    });
  });

  test("normalizes Arabic diacritics and alef variants", () => {
    expect(
      engine.suggest({
        text: "قَاعَةُ العُلُوم",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({ status: "suggestion", text: "Science Room" });
  });

  test("uses a known Arabic name spelling when available", () => {
    expect(
      engine.suggest({
        text: "محمد",
        sourceLanguage: "ar",
        kind: "person-name",
      }),
    ).toEqual({
      status: "suggestion",
      text: "Mohammed",
      method: "dictionary",
      approximate: true,
    });
  });

  test("transliterates unknown names in both directions approximately", () => {
    expect(
      engine.suggest({
        text: "زَيد",
        sourceLanguage: "ar",
        kind: "person-name",
      }),
    ).toMatchObject({ status: "suggestion", text: "zyd", approximate: true });

    expect(
      engine.suggest({
        text: "Thom",
        sourceLanguage: "en",
        kind: "person-name",
      }),
    ).toMatchObject({ status: "suggestion", text: "ثوم", approximate: true });
  });

  test("transliterates multi-part names and preserves their separators", () => {
    expect(
      engine.suggest({
        text: "محمد علي",
        sourceLanguage: "ar",
        kind: "person-name",
      }),
    ).toMatchObject({ status: "suggestion", text: "Mohammed Ali" });
  });

  test("supports adding local name spellings", () => {
    const customEngine = createTranslationEngine([
      {
        id: "local-names",
        version: 1,
        entries: [],
        nameEntries: [{ ar: "زَيد", en: "Zayd" }],
      },
    ]);

    expect(
      customEngine.suggest({
        text: "زيد",
        sourceLanguage: "ar",
        kind: "person-name",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Zayd",
      method: "dictionary",
    });
  });

  test("supports local dictionary packs with later packs taking precedence", () => {
    const customPack: DictionaryPack = {
      id: "school-custom",
      version: 1,
      entries: [{ ar: "رياضيات", en: "Maths" }],
    };
    const customEngine = createTranslationEngine([
      academicDictionaryPack,
      customPack,
    ]);

    expect(
      customEngine.suggest({
        text: "رياضيات",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({ status: "suggestion", text: "Maths" });
  });

  test("rejects duplicate entries within a dictionary pack", () => {
    expect(() =>
      createTranslationEngine([
        {
          id: "invalid",
          version: 1,
          entries: [
            { ar: "قاعة", en: "Room" },
            { ar: " قاعة ", en: "Hall" },
          ],
        },
      ]),
    ).toThrow("Duplicate dictionary entry");
  });

  test("reports empty input without creating a suggestion", () => {
    expect(
      engine.suggest({
        text: " ",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toEqual({ status: "unavailable", reason: "empty" });
  });

  test("translates full educational institution names (e.g. Sanaa Model School)", () => {
    expect(
      engine.suggest({
        text: "مدرسة صنعاء النموذجية",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toEqual({
      status: "suggestion",
      text: "Sanaa Model School",
      method: "dictionary",
      approximate: false,
    });

    expect(
      engine.suggest({
        text: "جامعة صنعاء",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Sanaa University",
    });

    expect(
      engine.suggest({
        text: "كلية الهندسة وتكنولوجيا المعلومات",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Faculty of Engineering and Information Technology",
    });

    expect(
      engine.suggest({
        text: "الرسوم الدراسية",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Tuition Fees",
    });

    expect(
      engine.suggest({
        text: "المنهج الوطني",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "National Curriculum",
    });
  });

  test("handles taa marbuta vs haa in user input", () => {
    expect(
      engine.suggest({
        text: "مدرسه صنعاء النموذجيه",
        sourceLanguage: "ar",
        kind: "label",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Sanaa Model School",
    });
  });

  test("translates multi-part Arabic compound person names", () => {
    expect(
      engine.suggest({
        text: "محمد عبد الرحمن",
        sourceLanguage: "ar",
        kind: "person-name",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Mohammed Abdulrahman",
    });

    expect(
      engine.suggest({
        text: "فاطمة الزهراء علي",
        sourceLanguage: "ar",
        kind: "person-name",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Fatimah Al-Zahra Ali",
    });

    expect(
      engine.suggest({
        text: "أبو بكر سالم",
        sourceLanguage: "ar",
        kind: "person-name",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Abu Bakr Salem",
    });

    expect(
      engine.suggest({
        text: "سيف الدين عمر",
        sourceLanguage: "ar",
        kind: "person-name",
      }),
    ).toMatchObject({
      status: "suggestion",
      text: "Saif Al-Din Omar",
    });
  });

  test("suggestion latency stays below the 10 ms p95 budget", () => {
    const text = Array.from({ length: 30 }, () => "قاعة").join(" ");
    const samples: number[] = [];

    for (let sample = 0; sample < 100; sample += 1) {
      const start = performance.now();
      engine.suggest({ text, sourceLanguage: "ar", kind: "label" });
      samples.push(performance.now() - start);
    }

    samples.sort((left, right) => left - right);
    expect(samples[94]!).toBeLessThan(10);
  });
});

describe("optional phonetic spelling", () => {
  test("returns approximate spelling in either direction for unknown labels", () => {
    expect(suggestPhoneticTransliteration("زيـد ٢", "ar")).toMatchObject({
      status: "suggestion",
      text: "zyd ٢",
      approximate: true,
    });
    expect(suggestPhoneticTransliteration("Orbis", "en")).toMatchObject({
      status: "suggestion",
      text: "وربيس",
      approximate: true,
    });
  });

  test("rejects mixed input and output that still has untranslated letters", () => {
    expect(suggestPhoneticTransliteration("مدرسة Orbis", "ar")).toEqual({
      status: "unavailable",
      reason: "unsupported-script",
    });
    expect(suggestPhoneticTransliteration("ژاله", "ar")).toEqual({
      status: "unavailable",
      reason: "unsupported-script",
    });
  });
});
