import { afterEach, beforeEach, expect, mock, test } from "bun:test";

const originalFetch = globalThis.fetch;
const install = mock(async () => "installer");
const remove = mock(() => {});
const updater = { install, addListener: () => ({ remove }) };
mock.module("expo", () => ({ requireOptionalNativeModule: () => updater }));
mock.module("expo-constants", () => ({ default: {} }));
mock.module("react-native", () => ({
  Platform: { OS: "android" },
  Linking: {},
}));

const { checkForMobileAppUpdate, installMobileUpdate } = await import(
  "../src/lib/app-updates.ts"
);
const url = "https://downloads.mulverse.com/releases/app.apk";
const checksum = "f".repeat(64);
let manifest;

beforeEach(() => {
  manifest = {
    update_available: true,
    latest_version: "2.0.0",
    artifact: { download_url: url, checksum_sha256: checksum },
  };
  globalThis.fetch = mock(async () => Response.json(manifest));
});
afterEach(() => {
  globalThis.fetch = originalFetch;
  mock.clearAllMocks();
});

test("requests the published universal APK and passes its exact version and checksum to Android", async () => {
  const release = await checkForMobileAppUpdate("1.9.9");
  expect(new URL(fetch.mock.calls[0][0]).searchParams.get("architecture")).toBe(
    "universal",
  );
  expect(release.status).toBe("update_available");
  await installMobileUpdate(release, () => {});
  expect(install).toHaveBeenCalledWith(url, "2.0.0", checksum);
  expect(remove).toHaveBeenCalledTimes(1);
});

test("rejects a downgrade, an untrusted host, and credentials in a download link", async () => {
  expect((await checkForMobileAppUpdate("2.0.1")).status).toBe("up_to_date");
  for (const invalid of [
    "https://mulverse.com.example.org/a.apk",
    "http://mulverse.com/a.apk",
    "https://user@mulverse.com/a.apk",
  ]) {
    manifest.artifact.download_url = invalid;
    expect((await checkForMobileAppUpdate("1.0.0")).status).toBe(
      "no_mobile_release",
    );
  }
  expect(install).not.toHaveBeenCalled();
});

test("removes the progress listener when verification fails", async () => {
  const release = await checkForMobileAppUpdate("1.0.0");
  install.mockRejectedValueOnce(new Error("Wrong signer"));
  await expect(installMobileUpdate(release, () => {})).rejects.toThrow(
    "Wrong signer",
  );
  expect(remove).toHaveBeenCalledTimes(1);
});
