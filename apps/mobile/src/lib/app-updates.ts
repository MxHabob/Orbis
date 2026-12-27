import Constants from "expo-constants";
import { requireOptionalNativeModule } from "expo";
import { Linking, Platform } from "react-native";

const MULVERSE_UPDATES_URL =
  "https://api.mulverse.com/api/v1/public/updates/check";
const APPLICATION_KEY = "ORBIS";
const REQUEST_TIMEOUT_MS = 10_000;

type PublicUpdateCheckResponse = {
  update_available?: boolean;
  current_version?: string;
  latest_version?: string | null;
  artifact?: {
    download_url?: string;
    checksum_sha256?: string | null;
    checksum?: string | null;
  } | null;
};

export type MobileAppUpdateCheck =
  | {
      status: "up_to_date";
      currentVersion: string;
      latestVersion: string;
    }
  | {
      status: "update_available";
      currentVersion: string;
      latestVersion: string;
      releaseUrl: string;
      checksum: string;
    }
  | { status: "no_mobile_release" };

function parseSemver(version: string): [number, number, number] | null {
  const match = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(
    version.trim(),
  );
  if (!match) return null;
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

function compareSemver(
  a: [number, number, number],
  b: [number, number, number],
) {
  for (let i = 0; i < 3; i += 1) {
    if (a[i] !== b[i]) return a[i] - b[i];
  }
  return 0;
}

function isTrustedDownloadUrl(url: string): boolean {
  try {
    const parsed = new URL(url);
    return (
      parsed.protocol === "https:" &&
      !parsed.username &&
      !parsed.password &&
      !parsed.port &&
      (parsed.hostname === "mulverse.com" ||
        parsed.hostname.endsWith(".mulverse.com"))
    );
  } catch {
    return false;
  }
}

export async function checkForMobileAppUpdate(
  currentVersion: string,
): Promise<MobileAppUpdateCheck> {
  const currentParts = parseSemver(currentVersion);
  if (!currentParts) {
    throw new Error(`Invalid installed app version: "${currentVersion}".`);
  }

  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS);

  try {
    const platform = Platform.OS === "ios" ? "ios" : "android";
    const params = new URLSearchParams({
      application_key: APPLICATION_KEY,
      channel: "stable",
      current_version: currentVersion.trim(),
      platform,
      architecture: platform === "android" ? "universal" : "arm64",
    });

    const response = await fetch(
      `${MULVERSE_UPDATES_URL}?${params.toString()}`,
      {
        headers: {
          Accept: "application/json",
        },
        signal: controller.signal,
      },
    );

    if (!response.ok) {
      throw new Error(`Update check failed (${response.status}).`);
    }

    const payload = (await response.json()) as PublicUpdateCheckResponse;
    const latestVersion = payload.latest_version?.trim();
    if (!latestVersion) {
      return { status: "no_mobile_release" };
    }

    const latestParts = parseSemver(latestVersion);
    if (!latestParts) {
      return { status: "no_mobile_release" };
    }

    const downloadUrl = payload.artifact?.download_url?.trim() ?? "";
    if (
      payload.update_available &&
      compareSemver(latestParts, currentParts) > 0 &&
      (platform === "ios"
        ? downloadUrl.startsWith("https://apps.apple.com/")
        : isTrustedDownloadUrl(downloadUrl))
    ) {
      return {
        status: "update_available",
        currentVersion,
        latestVersion,
        releaseUrl: downloadUrl,
        checksum:
          (
            payload.artifact?.checksum_sha256 ?? payload.artifact?.checksum
          )?.trim() ?? "",
      };
    }

    if (compareSemver(latestParts, currentParts) > 0) {
      return { status: "no_mobile_release" };
    }
    return {
      status: "up_to_date",
      currentVersion,
      latestVersion,
    };
  } finally {
    clearTimeout(timeout);
  }
}

export type AvailableRelease = Extract<
  MobileAppUpdateCheck,
  { status: "update_available" }
>;

interface AndroidUpdater {
  install(
    url: string,
    version: string,
    checksum: string,
  ): Promise<"installer" | "permission" | "store">;
  addListener(
    event: "onProgress",
    callback: (event: { percent: number }) => void,
  ): { remove(): void };
}

export async function installMobileUpdate(
  release: AvailableRelease,
  progress: (percent: number) => void,
) {
  if (Platform.OS === "ios") {
    if (!release.releaseUrl.startsWith("https://apps.apple.com/"))
      throw new Error("Missing App Store URL");
    await Linking.openURL(release.releaseUrl);
    return "store";
  }
  const updater = requireOptionalNativeModule<AndroidUpdater>("OrbisAppUpdate");
  if (!updater || !isTrustedDownloadUrl(release.releaseUrl))
    throw new Error("Update unavailable");
  const subscription = updater.addListener("onProgress", ({ percent }) =>
    progress(percent),
  );
  try {
    const status = await updater.install(
      release.releaseUrl,
      release.latestVersion,
      release.checksum,
    );
    if (status === "store") {
      const id = Constants.expoConfig?.android?.package;
      if (!id) throw new Error("Missing Android package");
      await Linking.openURL(
        "https://play.google.com/store/apps/details?id=" +
          encodeURIComponent(id),
      );
    }
    return status;
  } finally {
    subscription.remove();
  }
}
