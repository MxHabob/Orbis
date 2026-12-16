#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { normalizeUpdaterEndpoint } from "./prepare-tauri-updater-config.mjs";

const expectedPlatforms = ["windows-x86_64", "darwin-aarch64", "linux-x86_64"];
const optionalPlatforms = ["linux-x86_64-appimage", "linux-x86_64-deb"];
const defaultRetainedReleaseCount = 3;
const minRetainedReleaseCount = 2;
const maxRetainedReleaseCount = 20;
const immutableCacheControl = "public, max-age=31536000, immutable";
const manifestCacheControl = "no-cache, no-store, must-revalidate";
const artifactPatterns = {
  "windows-x86_64": /-setup\.exe$/,
  "darwin-aarch64": /\.app\.tar\.gz$/,
  "linux-x86_64": /\.AppImage$/,
  "linux-x86_64-appimage": /\.AppImage$/,
  "linux-x86_64-deb": /\.deb$/,
};
const installerSpecs = [
  {
    platform: "windows-x86_64",
    format: "nsis-exe",
    pattern: /-setup\.exe$/,
    contentType: "application/vnd.microsoft.portable-executable",
    alreadyInUpdater: true,
  },
  {
    platform: "macos-aarch64",
    format: "dmg",
    pattern: /\.dmg$/,
    contentType: "application/x-apple-diskimage",
    alreadyInUpdater: false,
  },
  {
    platform: "linux-x86_64",
    format: "deb",
    pattern: /\.deb$/,
    contentType: "application/vnd.debian.binary-package",
    alreadyInUpdater: false,
  },
  {
    platform: "linux-x86_64",
    format: "appimage",
    pattern: /\.AppImage$/,
    contentType: "application/octet-stream",
    alreadyInUpdater: true,
  },
];

export function resolveRetainedReleaseCount(
  rawValue = process.env.R2_RETAINED_RELEASES,
) {
  if (
    rawValue === undefined ||
    rawValue === null ||
    String(rawValue).trim() === ""
  ) {
    return defaultRetainedReleaseCount;
  }
  const parsed = Number(rawValue);
  if (
    !Number.isInteger(parsed) ||
    parsed < minRetainedReleaseCount ||
    parsed > maxRetainedReleaseCount
  ) {
    throw new Error(
      `R2_RETAINED_RELEASES must be an integer between ${minRetainedReleaseCount} and ${maxRetainedReleaseCount}; got '${rawValue}'.`,
    );
  }
  return parsed;
}

function sha256File(filePath) {
  const bytes = fs.readFileSync(filePath);
  return {
    sha256: createHash("sha256").update(bytes).digest("hex"),
    sizeBytes: bytes.length,
  };
}

function assertIsolatedDestination(destination, bucket, productPath) {
  const expectedPrefix = `s3://${bucket}${productPath}/`;
  if (!destination.startsWith(expectedPrefix) || destination.includes("..")) {
    throw new Error(
      `Refusing R2 upload outside isolated prefix '${expectedPrefix}': ${destination}`,
    );
  }
}

const semverTagPattern = /^(?:[a-z0-9-]+-)?v(\d+)\.(\d+)\.(\d+)$/;

function parseSemverTag(tag) {
  const match = semverTagPattern.exec(tag ?? "");
  if (!match) return null;
  return [Number(match[1]), Number(match[2]), Number(match[3])];
}

function compareReleaseTags(left, right) {
  const leftParts = parseSemverTag(left) ?? [0, 0, 0];
  const rightParts = parseSemverTag(right) ?? [0, 0, 0];
  for (let index = 0; index < leftParts.length; index += 1) {
    if (leftParts[index] !== rightParts[index]) {
      return leftParts[index] - rightParts[index];
    }
  }
  return 0;
}

export function planR2ReleasePrune({
  keys,
  productPath,
  latestTag,
  retainedCount = resolveRetainedReleaseCount(),
}) {
  const normalizedProductPath = `/${productPath.replace(/^\/+|\/+$/g, "")}`;
  if (
    !/^\/[a-z0-9][a-z0-9-]*(?:\/[a-z0-9][a-z0-9-]*)*$/.test(
      normalizedProductPath,
    )
  ) {
    throw new Error("R2 product path is invalid; refusing to prune.");
  }
  if (!parseSemverTag(latestTag)) {
    throw new Error(`Invalid latest release tag: ${latestTag ?? "(missing)"}.`);
  }
  const safeRetainedCount = resolveRetainedReleaseCount(retainedCount);
  const releasePrefix = `${normalizedProductPath.slice(1)}/releases/`;
  const versions = new Set();
  for (const key of keys) {
    if (typeof key !== "string" || !key.startsWith(releasePrefix)) continue;
    const [tag] = key.slice(releasePrefix.length).split("/");
    if (parseSemverTag(tag)) versions.add(tag);
  }

  if (!versions.has(latestTag)) {
    throw new Error(
      `The uploaded release ${latestTag} was not found in R2; refusing to prune.`,
    );
  }
  const sortedVersions = [...versions].sort(compareReleaseTags).reverse();
  if (sortedVersions[0] !== latestTag) {
    throw new Error(
      `Release ${latestTag} is not the newest version in R2; refusing to prune.`,
    );
  }
  return sortedVersions.slice(safeRetainedCount).map((tag) => ({
    tag,
    prefix: `${releasePrefix}${tag}/`,
  }));
}

export function createR2UploadPlan({
  updaterEndpoint,
  accountId,
  bucket,
  tag,
  packageDir,
  downloadsManifestPath,
}) {
  const endpoint = new URL(normalizeUpdaterEndpoint(updaterEndpoint));
  if (!/^[a-f0-9]{32}$/i.test(accountId ?? "")) {
    throw new Error(
      "CLOUDFLARE_R2_ACCOUNT_ID must be the 32-character Cloudflare account ID.",
    );
  }
  if (!/^[a-z0-9][a-z0-9-]{1,61}[a-z0-9]$/.test(bucket ?? "")) {
    throw new Error("CLOUDFLARE_R2_BUCKET must be a valid R2 bucket name.");
  }
  if (!/^v\d+\.\d+\.\d+$/.test(tag ?? "")) {
    throw new Error(`Invalid desktop release tag: ${tag ?? "(missing)"}.`);
  }

  const root = path.resolve(packageDir);
  const manifestPath = path.join(root, "latest.json");
  if (!fs.statSync(manifestPath, { throwIfNoEntry: false })?.isFile()) {
    throw new Error(`Updater manifest is missing: ${manifestPath}.`);
  }
  const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
  if (String(manifest.version).replace(/^v/, "") !== tag.slice(1)) {
    throw new Error(
      `Updater manifest version ${manifest.version} does not match ${tag}.`,
    );
  }
  const platformKeys = Object.keys(manifest.platforms ?? {});
  for (const requiredPlatform of expectedPlatforms) {
    if (!platformKeys.includes(requiredPlatform)) {
      throw new Error(
        `Updater manifest does not contain all expected platforms (${expectedPlatforms.join(", ")}).`,
      );
    }
  }
  for (const key of platformKeys) {
    if (!expectedPlatforms.includes(key) && !optionalPlatforms.includes(key)) {
      throw new Error(`Unexpected updater platform '${key}' in latest.json.`);
    }
  }

  const productPath = endpoint.pathname.replace(/\/latest\.json$/, "");
  const destination = `s3://${bucket}`;
  const s3Endpoint = `https://${accountId}.r2.cloudflarestorage.com`;
  const plan = [];
  const uploadedFiles = new Set();

  for (const platform of platformKeys) {
    const entry = manifest.platforms[platform];
    if (
      typeof entry?.url !== "string" ||
      typeof entry?.signature !== "string"
    ) {
      throw new Error(`Updater entry is incomplete for ${platform}.`);
    }
    const artifactUrl = new URL(entry.url);
    const filename = decodeURIComponent(artifactUrl.pathname.split("/").pop());
    const expectedUrl = new URL(
      `${productPath}/releases/${tag}/desktop/${encodeURIComponent(filename)}`,
      endpoint.origin,
    ).toString();
    if (
      !artifactPatterns[platform].test(filename) ||
      entry.url !== expectedUrl ||
      !entry.signature.trim()
    ) {
      throw new Error(`Updater URL or signature is invalid for ${platform}.`);
    }

    const source = path.join(root, filename);
    if (!fs.statSync(source, { throwIfNoEntry: false })?.isFile()) {
      throw new Error(`Updater bundle is missing: ${source}.`);
    }
    if (!uploadedFiles.has(filename)) {
      const dest = `${destination}${productPath}/releases/${tag}/desktop/${filename}`;
      assertIsolatedDestination(dest, bucket, productPath);
      uploadedFiles.add(filename);
      plan.push({
        source,
        destination: dest,
        endpointUrl: s3Endpoint,
        cacheControl: immutableCacheControl,
        contentType: "application/octet-stream",
      });
    }
  }

  const packageEntries = fs
    .readdirSync(root, { withFileTypes: true })
    .filter((entry) => entry.isFile())
    .map((entry) => entry.name)
    .sort();

  const downloadsPlatforms = {};
  for (const spec of installerSpecs) {
    const matched = packageEntries.find((name) => spec.pattern.test(name));
    if (!matched) continue;
    const filePath = path.join(root, matched);
    const { sha256, sizeBytes } = sha256File(filePath);
    const publicUrl = new URL(
      `${productPath}/releases/${tag}/desktop/${encodeURIComponent(matched)}`,
      endpoint.origin,
    ).toString();

    if (!spec.alreadyInUpdater && !uploadedFiles.has(matched)) {
      const dest = `${destination}${productPath}/releases/${tag}/desktop/${matched}`;
      assertIsolatedDestination(dest, bucket, productPath);
      uploadedFiles.add(matched);
      plan.push({
        source: filePath,
        destination: dest,
        endpointUrl: s3Endpoint,
        cacheControl: immutableCacheControl,
        contentType: spec.contentType,
      });
    }

    if (!downloadsPlatforms[spec.platform]) {
      downloadsPlatforms[spec.platform] = [];
    }
    downloadsPlatforms[spec.platform].push({
      format: spec.format,
      filename: matched,
      url: publicUrl,
      sha256,
      size_bytes: sizeBytes,
    });
  }

  let checksumsUrl = null;
  if (packageEntries.includes("SHA256SUMS.txt")) {
    const checksumPath = path.join(root, "SHA256SUMS.txt");
    const dest = `${destination}${productPath}/releases/${tag}/desktop/SHA256SUMS.txt`;
    assertIsolatedDestination(dest, bucket, productPath);
    plan.push({
      source: checksumPath,
      destination: dest,
      endpointUrl: s3Endpoint,
      cacheControl: immutableCacheControl,
      contentType: "text/plain; charset=utf-8",
    });
    checksumsUrl = new URL(
      `${productPath}/releases/${tag}/desktop/SHA256SUMS.txt`,
      endpoint.origin,
    ).toString();
  }

  const releaseManifestDest = `${destination}${productPath}/releases/${tag}/desktop/latest.json`;
  assertIsolatedDestination(releaseManifestDest, bucket, productPath);
  plan.push({
    source: manifestPath,
    destination: releaseManifestDest,
    endpointUrl: s3Endpoint,
    cacheControl: manifestCacheControl,
    contentType: "application/json",
  });

  if (downloadsManifestPath) {
    const downloadsPayload = {
      schema_version: 1,
      product: "orbis",
      version: tag.slice(1),
      tag,
      published_at: new Date().toISOString(),
      checksums_url: checksumsUrl,
      platforms: downloadsPlatforms,
    };
    fs.writeFileSync(
      downloadsManifestPath,
      `${JSON.stringify(downloadsPayload, null, 2)}\n`,
      "utf8",
    );
    const downloadsDest = `${destination}${productPath}/downloads.json`;
    assertIsolatedDestination(downloadsDest, bucket, productPath);
    plan.push({
      source: downloadsManifestPath,
      destination: downloadsDest,
      endpointUrl: s3Endpoint,
      cacheControl: manifestCacheControl,
      contentType: "application/json",
    });
  }

  const latestDest = `${destination}${productPath}/latest.json`;
  assertIsolatedDestination(latestDest, bucket, productPath);
  plan.push({
    source: manifestPath,
    destination: latestDest,
    endpointUrl: s3Endpoint,
    cacheControl: manifestCacheControl,
    contentType: "application/json",
  });
  return plan;
}

function executeUploadAndPrune({
  plan,
  pruneProductPath,
  accountId,
  bucket,
  tag,
  dryRun = false,
}) {
  const retainedCount = resolveRetainedReleaseCount();
  for (const upload of plan) {
    if (dryRun) {
      console.log(
        `[dry-run] upload ${upload.source} -> ${upload.destination} (${upload.contentType}; ${upload.cacheControl})`,
      );
      continue;
    }
    const result = spawnSync(
      "aws",
      [
        "s3",
        "cp",
        upload.source,
        upload.destination,
        "--endpoint-url",
        upload.endpointUrl,
        "--region",
        "auto",
        "--cache-control",
        upload.cacheControl,
        "--content-type",
        upload.contentType,
        "--only-show-errors",
      ],
      { stdio: "inherit" },
    );
    if (result.error) {
      throw new Error(`Could not start AWS CLI: ${result.error.message}`);
    }
    if (result.status !== 0) {
      throw new Error(`R2 upload failed with exit code ${result.status}.`);
    }
  }

  if (dryRun) {
    console.log(
      `[dry-run] prune ${pruneProductPath}/releases/ retaining ${retainedCount} newest releases (latest: ${tag}).`,
    );
    return;
  }

  const endpointUrl = `https://${accountId}.r2.cloudflarestorage.com`;
  const listed = spawnSync(
    "aws",
    [
      "s3api",
      "list-objects-v2",
      "--bucket",
      bucket,
      "--prefix",
      `${pruneProductPath.slice(1)}/releases/`,
      "--endpoint-url",
      endpointUrl,
      "--region",
      "auto",
      "--query",
      "Contents[].Key",
      "--output",
      "json",
    ],
    { encoding: "utf8", maxBuffer: 10 * 1024 * 1024 },
  );
  if (listed.error) {
    throw new Error(`Could not list R2 objects: ${listed.error.message}`);
  }
  if (listed.status !== 0) {
    throw new Error(`Could not list R2 objects (exit code ${listed.status}).`);
  }
  const keys = JSON.parse(listed.stdout || "[]") ?? [];
  if (!Array.isArray(keys)) {
    throw new Error("R2 returned an invalid object listing.");
  }
  const obsoleteReleases = planR2ReleasePrune({
    keys,
    productPath: pruneProductPath,
    latestTag: tag,
  });
  for (const release of obsoleteReleases) {
    const result = spawnSync(
      "aws",
      [
        "s3",
        "rm",
        `s3://${bucket}/${release.prefix}`,
        "--recursive",
        "--endpoint-url",
        endpointUrl,
        "--region",
        "auto",
        "--only-show-errors",
      ],
      { stdio: "inherit" },
    );
    if (result.error) {
      throw new Error(
        `Could not start AWS CLI cleanup: ${result.error.message}`,
      );
    }
    if (result.status !== 0) {
      throw new Error(
        `Could not prune R2 release ${release.tag} (exit code ${result.status}).`,
      );
    }
    console.log(
      `Removed expired R2 release ${release.tag} (${pruneProductPath}).`,
    );
  }
}

function runComponents(componentSpecs) {
  const accountId = process.env.CLOUDFLARE_R2_ACCOUNT_ID;
  const bucket = process.env.CLOUDFLARE_R2_BUCKET;
  const tag = process.env.RELEASE_TAG;
  if (!/^[a-f0-9]{32}$/i.test(accountId ?? "")) {
    throw new Error(
      "CLOUDFLARE_R2_ACCOUNT_ID must be the 32-character Cloudflare account ID.",
    );
  }
  if (!/^[a-z0-9][a-z0-9-]{1,61}[a-z0-9]$/.test(bucket ?? "")) {
    throw new Error("CLOUDFLARE_R2_BUCKET must be a valid R2 bucket name.");
  }
  if (!parseSemverTag(tag)) {
    throw new Error(`Invalid RELEASE_TAG: ${tag ?? "(missing)"}.`);
  }

  const endpoint = new URL(
    normalizeUpdaterEndpoint(process.env.TAURI_UPDATER_ENDPOINT),
  );
  const baseProductPath = endpoint.pathname
    .replace(/\/latest\.json$/, "")
    .replace(/\/+$/, "");
  const s3Endpoint = `https://${accountId}.r2.cloudflarestorage.com`;
  const tempDir = fs.mkdtempSync(path.join(process.cwd(), ".r2-manifests-"));

  try {
    for (const spec of componentSpecs) {
      const colonIdx = spec.indexOf(":");
      if (colonIdx <= 0) throw new Error(`Invalid --component spec: ${spec}`);
      const componentName = spec.slice(0, colonIdx).trim();
      const dirs = spec
        .slice(colonIdx + 1)
        .split(",")
        .map((d) => d.trim())
        .filter(Boolean);
      const files = dirs.flatMap((dir) =>
        fs.existsSync(dir)
          ? fs
              .readdirSync(dir, { withFileTypes: true })
              .filter((d) => d.isFile())
              .map((d) => path.join(dir, d.name))
          : [],
      );
      if (files.length === 0) continue;

      const componentPath = `${baseProductPath}/releases/${tag}/${componentName}`;
      const plan = [];
      const platforms = {};
      for (const filePath of files) {
        const filename = path.basename(filePath);
        const key = `${componentPath.slice(1)}/${filename}`;
        const isJson = filename.endsWith(".json");
        plan.push({
          source: filePath,
          destination: `s3://${bucket}/${key}`,
          endpointUrl: s3Endpoint,
          cacheControl: isJson
            ? "no-cache, no-store, must-revalidate"
            : "public, max-age=31536000, immutable",
          contentType: isJson ? "application/json" : "application/octet-stream",
        });
        if (isJson) {
          plan.push({
            source: filePath,
            destination: `s3://${bucket}${baseProductPath}/releases/${componentName}-${filename}`,
            endpointUrl: s3Endpoint,
            cacheControl: "no-cache, no-store, must-revalidate",
            contentType: "application/json",
          });
          continue;
        }
        const platformKey = filename.includes("windows")
          ? "windows-x86_64"
          : filename.includes("linux")
            ? "linux-x86_64"
            : filename.includes("apple-darwin") || filename.includes("macos")
              ? "darwin-aarch64"
              : filename;
        platforms[platformKey] = {
          filename,
          url: new URL(`/${key}`, endpoint.origin).toString(),
        };
      }

      const manifestPath = path.join(tempDir, `${componentName}-latest.json`);
      const parsedVersion = parseSemverTag(tag);
      fs.writeFileSync(
        manifestPath,
        `${JSON.stringify({ version: parsedVersion ? parsedVersion.join(".") : tag.slice(1), tag, pub_date: new Date().toISOString(), platforms }, null, 2)}\n`,
        "utf8",
      );
      plan.push({
        source: manifestPath,
        destination: `s3://${bucket}${baseProductPath}/releases/latest-${componentName}.json`,
        endpointUrl: s3Endpoint,
        cacheControl: "no-cache, no-store, must-revalidate",
        contentType: "application/json",
      });

      executeUploadAndPrune({
        plan,
        pruneProductPath: baseProductPath,
        accountId,
        bucket,
        tag,
      });
      console.log(
        `Uploaded ${componentName} release artifacts and latest.json to R2 (${componentPath}).`,
      );
    }
  } finally {
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
}

function run() {
  const dryRun = process.argv.includes("--dry-run");
  if (
    !dryRun &&
    (!process.env.CLOUDFLARE_R2_ACCESS_KEY_ID ||
      !process.env.CLOUDFLARE_R2_SECRET_ACCESS_KEY)
  ) {
    throw new Error(
      "Set CLOUDFLARE_R2_ACCESS_KEY_ID and CLOUDFLARE_R2_SECRET_ACCESS_KEY in GitHub Actions secrets.",
    );
  }

  const componentSpecs = [];
  const args = process.argv.slice(2);
  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === "--component" && args[i + 1]) {
      componentSpecs.push(args[i + 1]);
      i += 1;
    }
  }
  if (componentSpecs.length > 0) {
    runComponents(componentSpecs);
    return;
  }

  const tempDir = fs.mkdtempSync(path.join(process.cwd(), ".r2-downloads-"));
  try {
    const downloadsManifestPath = path.join(tempDir, "downloads.json");
    const plan = createR2UploadPlan({
      updaterEndpoint: process.env.TAURI_UPDATER_ENDPOINT,
      accountId: process.env.CLOUDFLARE_R2_ACCOUNT_ID,
      bucket: process.env.CLOUDFLARE_R2_BUCKET,
      tag: process.env.RELEASE_TAG,
      packageDir: path.resolve(
        process.env.R2_RELEASE_PACKAGE ?? "release-package",
      ),
      downloadsManifestPath,
    });
    const productPath = new URL(
      normalizeUpdaterEndpoint(process.env.TAURI_UPDATER_ENDPOINT),
    ).pathname.replace(/\/latest\.json$/, "");

    executeUploadAndPrune({
      plan,
      pruneProductPath: productPath,
      accountId: process.env.CLOUDFLARE_R2_ACCOUNT_ID,
      bucket: process.env.CLOUDFLARE_R2_BUCKET,
      tag: process.env.RELEASE_TAG,
      dryRun,
    });
    console.log(
      `${dryRun ? "[dry-run] Verified" : "Uploaded"} Orbis signed updater bundles, installers, downloads.json, and latest.json to R2.`,
    );
  } finally {
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  try {
    run();
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  }
}
