#!/usr/bin/env node
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readFile, stat } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { loadReleaseMetadata } from "./mulverse-release-metadata.mjs";
import {
  desktopTargets,
  downloadDesktopRelease,
} from "./download-desktop-release-r2.mjs";
import { normalizeUpdaterEndpoint } from "../apps/desktop/scripts/prepare-tauri-updater-config.mjs";

const cliTargets = [
  { platform: "linux", format: "tar.gz" },
  { platform: "windows", format: "zip" },
];

async function archivedCliArtifacts(version, endpoint, fetcher) {
  const directory = new URL(
    `releases/v${version}/cli/`,
    normalizeUpdaterEndpoint(endpoint),
  );
  return Promise.all(
    cliTargets.map(async ({ platform, format }) => {
      const fileName = `Orbis-CLI-${version}-${platform}-x86_64.${format}`;
      const downloadUrl = new URL(fileName, directory).href;
      const response = await fetcher(downloadUrl, {
        redirect: "error",
        signal: AbortSignal.timeout(300_000),
      });
      if (response.status === 404) return null;
      if (!response.ok)
        throw new Error(`R2 returned HTTP ${response.status} for ${fileName}.`);
      const hash = createHash("sha256");
      let size = 0;
      for await (const chunk of response.body) {
        hash.update(chunk);
        size += chunk.byteLength;
      }
      return {
        fileName,
        downloadUrl,
        size,
        checksum: hash.digest("hex"),
        signature: null,
        platform,
        architecture: "x86_64",
        component: "cli",
        format,
      };
    }),
  );
}

export async function syncMulverseRelease({
  version,
  artifactDir,
  apiBaseUrl,
  apiToken,
  applicationId,
  channelKey = "stable",
  fetcher = fetch,
  application = "desktop",
  endpoint,
  triggerComponent,
  requireComplete = false,
}) {
  apiBaseUrl = apiBaseUrl?.replace(/\/+$/, "");

  if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) {
    throw new Error(`Invalid release version: ${version}`);
  }
  if ((application === "desktop" || triggerComponent) && !artifactDir)
    throw new Error("RELEASE_ARTIFACT_DIR is required.");
  for (const [name, value] of Object.entries({
    MULVERSE_API_BASE_URL: apiBaseUrl,
    MULVERSE_API_TOKEN: apiToken,
    MULVERSE_APPLICATION_ID: applicationId,
  })) {
    if (!value)
      throw new Error(`Missing required environment variable ${name}.`);
  }

  const apiUrl = new URL(apiBaseUrl);
  if (
    apiUrl.protocol !== "https:" ||
    apiUrl.username ||
    apiUrl.password ||
    apiUrl.search ||
    apiUrl.hash
  ) {
    throw new Error(
      "MULVERSE_API_BASE_URL must be HTTPS without credentials, query, or fragment.",
    );
  }

  async function request(
    pathname,
    options = {},
    { expected = [200], retries = 3 } = {},
  ) {
    const url = `${apiBaseUrl}${pathname}`;
    let lastError;
    for (let attempt = 0; attempt <= retries; attempt += 1) {
      try {
        const response = await fetcher(url, {
          redirect: "error",
          ...options,
          signal: options.signal ?? AbortSignal.timeout(30 * 60 * 1000),
          headers: {
            Authorization: `Bearer ${apiToken}`,
            ...options.headers,
          },
        });
        if (expected.includes(response.status)) {
          if (response.status === 204) return null;
          return await response.json();
        }

        const body = await response.text();
        if (
          [429, 500, 502, 503, 504].includes(response.status) &&
          attempt < retries
        ) {
          await new Promise((resolve) =>
            setTimeout(resolve, 500 * 2 ** attempt),
          );
          continue;
        }
        const error = new Error(
          `Mulverse API ${options.method ?? "GET"} ${pathname} returned ${response.status}: ${body}`,
        );
        error.status = response.status;
        throw error;
      } catch (error) {
        if (error.status || attempt >= retries) throw error;
        lastError = error;
        await new Promise((resolve) => setTimeout(resolve, 500 * 2 ** attempt));
      }
    }
    throw lastError;
  }

  async function digestFile(filePath) {
    const hash = createHash("sha256");
    for await (const chunk of createReadStream(filePath)) hash.update(chunk);
    const fileStat = await stat(filePath);
    return { checksum: hash.digest("hex"), size: fileStat.size };
  }

  async function desktopMetadata() {
    const metadata = JSON.parse(
      await readFile(path.join(artifactDir, "latest.json"), "utf8"),
    );
    if (
      String(metadata.version).replace(/^v/, "") !== version ||
      !metadata.notes?.trim()
    ) {
      throw new Error(
        `Updater metadata does not match release ${version} or is missing release notes.`,
      );
    }

    const artifacts = [];
    for (const {
      target,
      platform,
      architecture,
      optional,
      pattern,
    } of desktopTargets) {
      const entry = metadata.platforms?.[target];
      if (!entry && optional) continue;
      const parsedUrl = new URL(entry?.url ?? "");
      const fileName = decodeURIComponent(parsedUrl.pathname.split("/").at(-1));
      if (
        parsedUrl.protocol !== "https:" ||
        parsedUrl.username ||
        parsedUrl.password ||
        (parsedUrl.hostname !== "updates.mulverse.com" &&
          !parsedUrl.hostname.endsWith(".mulverse.com")) ||
        !/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(fileName) ||
        !pattern.test(fileName) ||
        !entry.signature?.trim()
      ) {
        throw new Error(`Invalid Mulverse updater metadata for ${target}.`);
      }
      const { checksum, size } = await digestFile(
        path.join(artifactDir, fileName),
      );
      artifacts.push({
        fileName,
        platform,
        architecture,
        label: target,
        checksum,
        size,
        signature: entry.signature.trim(),
        downloadUrl: parsedUrl.href,
      });
    }

    return { releaseNotes: metadata.notes, artifacts };
  }

  let metadata;
  if (triggerComponent) {
    const components = ["mobile", "web", "api"];
    const [records, desktop] = await Promise.all([
      Promise.all(
        components.map((component) =>
          loadReleaseMetadata({
            application: component,
            version,
            endpoint,
            fetcher,
            allowMissing: true,
          }),
        ),
      ),
      fetcher(
        new URL(
          `releases/v${version}/desktop/latest.json`,
          normalizeUpdaterEndpoint(endpoint),
        ),
        {
          redirect: "error",
          signal: AbortSignal.timeout(30_000),
        },
      ),
    ]);
    if (!desktop.ok && desktop.status !== 404)
      throw new Error(
        `R2 returned HTTP ${desktop.status} for the desktop manifest.`,
      );
    const missing = components.filter((_, index) => !records[index]);
    if (!desktop.ok) missing.push("desktop");
    const cli = missing.length
      ? []
      : await archivedCliArtifacts(version, endpoint, fetcher);
    if (cli.some((artifact) => !artifact)) missing.push("cli");
    if (missing.length) {
      const message = `Orbis v${version} is waiting for archived artifacts: ${missing.join(", ")}.`;
      if (requireComplete || missing.includes(triggerComponent))
        throw new Error(message);
      console.log(message);
      return;
    }
    await downloadDesktopRelease({
      version,
      updaterEndpoint: endpoint,
      artifactDir,
      fetcher,
    });
    metadata = await desktopMetadata();
    metadata.artifacts = [
      ...metadata.artifacts.map((artifact) => ({
        ...artifact,
        component: "desktop",
        format: artifact.fileName.endsWith(".app.tar.gz")
          ? "app.tar.gz"
          : artifact.fileName.split(".").at(-1).toLowerCase(),
      })),
      ...records.flatMap((record, index) =>
        record.artifacts.map((artifact) => ({
          ...artifact,
          component: components[index],
          format: components[index] === "mobile" ? "apk" : "oci",
        })),
      ),
      ...cli,
    ];
  } else {
    metadata =
      application === "desktop"
        ? await desktopMetadata()
        : await loadReleaseMetadata({
            application,
            version,
            endpoint,
            fetcher,
          });
  }
  const { releaseNotes, artifacts } = metadata;

  if (typeof releaseNotes !== "string" || !releaseNotes.trim()) {
    throw new Error("Release notes are missing.");
  }
  for (const artifact of artifacts) {
    const url = new URL(artifact.downloadUrl);
    if (
      url.protocol !== "https:" ||
      url.username ||
      url.password ||
      !(
        url.hostname === "mulverse.com" ||
        url.hostname.endsWith(".mulverse.com")
      ) ||
      !/^[a-f0-9]{64}$/.test(artifact.checksum ?? "") ||
      !Number.isSafeInteger(artifact.size) ||
      artifact.size <= 0 ||
      (artifact.signature !== null && typeof artifact.signature !== "string")
    ) {
      throw new Error(`Invalid artifact metadata for ${artifact.fileName}.`);
    }
  }

  async function listChannels() {
    return request(
      `/api/v1/admin/applications/${encodeURIComponent(applicationId)}/channels`,
    );
  }

  let channels = await listChannels();
  let channel = channels.find(
    (candidate) => candidate.stable_key === channelKey,
  );
  if (!channel) {
    const channelLabel = channelKey
      .split(/[-_]+/)
      .filter(Boolean)
      .map((part) => part[0].toUpperCase() + part.slice(1))
      .join(" ");
    try {
      channel = await request(
        `/api/v1/admin/applications/${encodeURIComponent(applicationId)}/channels`,
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            stable_key: channelKey,
            name: channelLabel || channelKey,
            description: null,
            display_order: channelKey === "stable" ? 1 : null,
          }),
        },
        { expected: [201] },
      );
    } catch (error) {
      if (error.status !== 409) throw error;
      channels = await listChannels();
      channel = channels.find(
        (candidate) => candidate.stable_key === channelKey,
      );
      if (!channel) throw error;
    }
  }
  if (channel.application_id !== applicationId || channel.status !== "active")
    throw new Error(`Mulverse channel '${channelKey}' is not active.`);

  async function listReleases() {
    return request(
      `/api/v1/admin/applications/${encodeURIComponent(applicationId)}/releases`,
    );
  }

  let releases = await listReleases();
  let release = releases.find((candidate) => candidate.version === version);
  if (release) {
    if (release.channel_id !== channel.id) {
      throw new Error(
        `Version ${version} already exists in a different Mulverse channel.`,
      );
    }
    if ((release.release_notes ?? "") !== releaseNotes) {
      throw new Error(
        `Version ${version} already exists with different release notes.`,
      );
    }
  } else {
    try {
      release = await request(
        `/api/v1/admin/applications/${encodeURIComponent(applicationId)}/releases`,
        {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            channel_id: channel.id,
            version,
            release_notes: releaseNotes,
            min_upgrade_version: null,
          }),
        },
        { expected: [201] },
      );
    } catch (error) {
      if (error.status !== 409) throw error;
      releases = await listReleases();
      release = releases.find((candidate) => candidate.version === version);
      if (!release || release.channel_id !== channel.id) throw error;
      if ((release.release_notes ?? "") !== releaseNotes) {
        throw new Error(
          `Version ${version} already exists with different release notes.`,
        );
      }
    }
  }
  if (release.status === "withdrawn") {
    throw new Error(
      `Mulverse release ${version} is withdrawn and cannot be republished.`,
    );
  }
  if (
    release.application_id !== applicationId ||
    release.version !== version ||
    release.channel_id !== channel.id
  ) {
    throw new Error(
      `Mulverse returned inconsistent metadata for release ${version}.`,
    );
  }

  let registeredArtifacts = await request(
    `/api/v1/admin/releases/${release.id}/artifacts`,
  );
  function sameTarget(record, artifact) {
    const compatibleDesktop =
      artifact.component === "desktop" &&
      (record.component == null || record.component === "");
    return (
      record.platform === artifact.platform &&
      record.architecture === artifact.architecture &&
      (compatibleDesktop ||
        ((record.component ?? "") === (artifact.component ?? "") &&
          (record.format ?? "") === (artifact.format ?? "")))
    );
  }

  function matchesArtifact(record, artifact) {
    return (
      record.status === "available" &&
      record.file_name === artifact.fileName &&
      sameTarget(record, artifact) &&
      record.storage_path === artifact.downloadUrl &&
      record.checksum_sha256.toLowerCase() === artifact.checksum &&
      Number(record.file_size_bytes) === artifact.size &&
      record.signature === artifact.signature
    );
  }

  for (const artifact of artifacts) {
    const existing = registeredArtifacts.find((candidate) =>
      sameTarget(candidate, artifact),
    );
    if (existing) {
      if (!matchesArtifact(existing, artifact)) {
        throw new Error(
          `Existing Mulverse artifact ${artifact.platform}-${artifact.architecture} does not match the release manifest.`,
        );
      }
      console.log(
        `Reusing verified ${artifact.fileName} artifact ${existing.id}.`,
      );
      continue;
    }

    const registered = await request(
      `/api/v1/admin/releases/${release.id}/artifacts`,
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          component: artifact.component,
          format: artifact.format,
          platform: artifact.platform,
          architecture: artifact.architecture,
          file_name: artifact.fileName,
          storage_path: artifact.downloadUrl,
          checksum_sha256: artifact.checksum,
          signature: artifact.signature,
          file_size_bytes: artifact.size,
        }),
      },
      { expected: [200, 201], retries: 2 },
    );
    if (!matchesArtifact(registered, artifact)) {
      throw new Error(
        `Mulverse did not confirm the uploaded ${artifact.fileName} artifact.`,
      );
    }
    registeredArtifacts.push(registered);
    console.log(
      `Registered and verified reference for ${artifact.fileName}, artifact ${registered.id}.`,
    );
  }

  registeredArtifacts = await request(
    `/api/v1/admin/releases/${release.id}/artifacts`,
  );
  const artifactIds = [];
  for (const artifact of artifacts) {
    const registered = registeredArtifacts.find((candidate) =>
      sameTarget(candidate, artifact),
    );
    if (!registered || !matchesArtifact(registered, artifact)) {
      throw new Error(
        `Mulverse did not persist the expected ${artifact.fileName} artifact.`,
      );
    }
    artifactIds.push(registered.id);
  }

  if (release.status !== "published") {
    const published = await request(
      `/api/v1/admin/releases/${release.id}/publish`,
      triggerComponent
        ? {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ artifact_ids: artifactIds }),
          }
        : { method: "POST" },
      { expected: [200] },
    );
    if (published.status !== "published") {
      throw new Error(`Mulverse did not publish version ${version}.`);
    }
  }

  console.log(
    `Published Orbis ${version} to Mulverse channel '${channelKey}'.`,
  );
}

if (
  process.argv[1] &&
  fileURLToPath(import.meta.url) === path.resolve(process.argv[1])
) {
  await syncMulverseRelease({
    version: process.env.RELEASE_VERSION ?? process.argv[2],
    artifactDir: process.env.RELEASE_ARTIFACT_DIR ?? process.argv[3],
    apiBaseUrl: process.env.MULVERSE_API_BASE_URL,
    apiToken: process.env.MULVERSE_API_TOKEN,
    applicationId:
      process.env.MULVERSE_APPLICATION_ID || process.env.MULVERSE_PRODUCT_ID,
    channelKey: process.env.MULVERSE_CHANNEL_STABLE_KEY,
    application: process.env.RELEASE_APPLICATION,
    endpoint: process.env.TAURI_UPDATER_ENDPOINT,
    triggerComponent: process.env.RELEASE_TRIGGER_COMPONENT,
    requireComplete: process.env.RELEASE_REQUIRE_COMPLETE === "true",
  });
}
