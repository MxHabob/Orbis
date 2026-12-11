#!/usr/bin/env node
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { readFile, stat } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { loadReleaseMetadata } from "./mulverse-release-metadata.mjs";
import { desktopTargets } from "./download-desktop-release-r2.mjs";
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
}) {
  apiBaseUrl = apiBaseUrl?.replace(/\/+$/, "");

  if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) {
    throw new Error(`Invalid release version: ${version}`);
  }
  if (application === "desktop" && !artifactDir)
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

  const { releaseNotes, artifacts } =
    application === "desktop"
      ? await desktopMetadata()
      : await loadReleaseMetadata({ application, version, endpoint, fetcher });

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

  const channels = await request(
    `/api/v1/admin/applications/${encodeURIComponent(applicationId)}/channels`,
  );
  const channel = channels.find(
    (candidate) => candidate.stable_key === channelKey,
  );
  if (!channel)
    throw new Error(`Mulverse channel '${channelKey}' does not exist.`);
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
  function matchesArtifact(record, artifact) {
    return (
      record.status === "available" &&
      record.file_name === artifact.fileName &&
      record.platform === artifact.platform &&
      record.architecture === artifact.architecture &&
      record.storage_path === artifact.downloadUrl &&
      record.checksum_sha256.toLowerCase() === artifact.checksum &&
      Number(record.file_size_bytes) === artifact.size &&
      record.signature === artifact.signature
    );
  }

  for (const artifact of artifacts) {
    const existing = registeredArtifacts.find(
      (candidate) =>
        candidate.platform === artifact.platform &&
        candidate.architecture === artifact.architecture,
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
    if (
      registered.file_name !== artifact.fileName ||
      registered.platform !== artifact.platform ||
      registered.architecture !== artifact.architecture ||
      registered.checksum_sha256?.toLowerCase() !== artifact.checksum ||
      Number(registered.file_size_bytes) !== artifact.size ||
      registered.signature !== artifact.signature
    ) {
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
  for (const artifact of artifacts) {
    const registered = registeredArtifacts.find(
      (candidate) =>
        candidate.platform === artifact.platform &&
        candidate.architecture === artifact.architecture,
    );
    if (!registered || !matchesArtifact(registered, artifact)) {
      throw new Error(
        `Mulverse did not persist the expected ${artifact.fileName} artifact.`,
      );
    }
  }

  if (release.status !== "published") {
    const published = await request(
      `/api/v1/admin/releases/${release.id}/publish`,
      { method: "POST" },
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
  });
}
