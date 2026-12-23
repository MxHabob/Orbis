import { describe, expect, it } from "bun:test";
import { INITIAL_ONBOARDING_VALUES } from "./types";
import {
  applySetupRegion,
  detectSetupRegion,
  type RegionDerivedField,
} from "./setup-regions";

describe("detectSetupRegion", () => {
  it("prefers authoritative OS timezone over en-US locale", () => {
    expect(
      detectSetupRegion(
        {
          os_locale: "en-US",
          timezone: "Asia/Riyadh",
          navigator_languages: ["en-US", "en"],
        },
        "ar",
      ),
    ).toBe("SA");

    expect(
      detectSetupRegion(
        {
          os_locale: "en_US",
          timezone: "Asia/Aden",
          navigator_languages: ["en-US"],
        },
        "ar",
      ),
    ).toBe("YE");
  });

  it("matches locale matching the active app language when timezone has no direct match", () => {
    expect(
      detectSetupRegion(
        {
          os_locale: "ar_EG",
          timezone: "Etc/UTC",
          navigator_languages: ["en-US", "ar-EG"],
        },
        "ar",
      ),
    ).toBe("EG");
  });

  it("does not override Arabic UI with US when OS locale is en-US and timezone is UTC", () => {
    expect(
      detectSetupRegion(
        {
          os_locale: "en-US",
          timezone: "Etc/UTC",
          navigator_languages: ["en-US", "en"],
        },
        "ar",
      ),
    ).toBeUndefined();
  });

  it("allows en-US fallback when active UI language is English", () => {
    expect(
      detectSetupRegion(
        {
          os_locale: "en-US",
          timezone: "Etc/UTC",
          navigator_languages: ["en-US"],
        },
        "en",
      ),
    ).toBe("US");
  });
});

describe("applySetupRegion with dirty-field tracking", () => {
  it("updates all derived fields when nothing is dirty", () => {
    const form = { ...INITIAL_ONBOARDING_VALUES };
    applySetupRegion(form, "YE", "ar");
    expect(form.countryCode).toBe("YE");
    expect(form.baseCurrencyCode).toBe("YER");
    expect(form.timezone).toBe("Asia/Aden");
    expect(form.dateFormat).toBe("YYYY-MM-DD");
  });

  it("preserves manually edited fields when country changes", () => {
    const form = {
      ...INITIAL_ONBOARDING_VALUES,
      baseCurrencyCode: "USD",
      timezone: "Asia/Dubai",
    };
    const dirty = new Set<RegionDerivedField>(["baseCurrencyCode", "timezone"]);

    applySetupRegion(form, "YE", "ar", dirty);
    expect(form.countryCode).toBe("YE");
    expect(form.baseCurrencyCode).toBe("USD");
    expect(form.timezone).toBe("Asia/Dubai");
    expect(form.dateFormat).toBe("YYYY-MM-DD");
  });
});
