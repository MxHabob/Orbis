import { Platform } from "react-native";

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
      architecture: "arm64",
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
      isTrustedDownloadUrl(downloadUrl)
    ) {
      return {
        status: "update_available",
        currentVersion,
        latestVersion,
        releaseUrl: downloadUrl,
      };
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
