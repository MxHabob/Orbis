#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { normalizeUpdaterEndpoint } from "./prepare-tauri-updater-config.mjs";

const expectedPlatforms = ["windows-x86_64", "darwin-aarch64", "linux-x86_64"];
const retainedReleaseCount = 3;
const artifactPatterns = {
  "windows-x86_64": /-setup\.exe$/,
  "darwin-aarch64": /\.app\.tar\.gz$/,
  "linux-x86_64": /\.AppImage$/,
};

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

export function planR2ReleasePrune({ keys, productPath, latestTag }) {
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
  return sortedVersions.slice(retainedReleaseCount).map((tag) => ({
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
  if (
    Object.keys(manifest.platforms ?? {})
      .sort()
      .join(",") !== expectedPlatforms.slice().sort().join(",")
  ) {
    throw new Error(
      `Updater manifest does not contain all expected platforms (${expectedPlatforms.join(", ")}).`,
    );
  }

  const productPath = endpoint.pathname.replace(/\/latest\.json$/, "");
  const destination = `s3://${bucket}`;
  const s3Endpoint = `https://${accountId}.r2.cloudflarestorage.com`;
  const plan = [];
  for (const platform of expectedPlatforms) {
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
      `${productPath}/releases/${tag}/${encodeURIComponent(filename)}`,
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
    plan.push({
      source,
      destination: `${destination}${productPath}/releases/${tag}/${filename}`,
      endpointUrl: s3Endpoint,
      cacheControl: "public, max-age=31536000, immutable",
      contentType: "application/octet-stream",
    });
  }

  plan.push({
    source: manifestPath,
    destination: `${destination}${productPath}/latest.json`,
    endpointUrl: s3Endpoint,
    cacheControl: "no-cache, no-store, must-revalidate",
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
}) {
  for (const upload of plan) {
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

      const componentPath = `${baseProductPath}/${componentName}`;
      const plan = [];
      const platforms = {};
      for (const filePath of files) {
        const filename = path.basename(filePath);
        const key = `${componentPath.slice(1)}/releases/${tag}/${filename}`;
        plan.push({
          source: filePath,
          destination: `s3://${bucket}/${key}`,
          endpointUrl: s3Endpoint,
          cacheControl: "public, max-age=31536000, immutable",
          contentType: "application/octet-stream",
        });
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
        destination: `s3://${bucket}${componentPath}/latest.json`,
        endpointUrl: s3Endpoint,
        cacheControl: "no-cache, no-store, must-revalidate",
        contentType: "application/json",
      });

      executeUploadAndPrune({
        plan,
        pruneProductPath: componentPath,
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
  if (
    !process.env.CLOUDFLARE_R2_ACCESS_KEY_ID ||
    !process.env.CLOUDFLARE_R2_SECRET_ACCESS_KEY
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

  const plan = createR2UploadPlan({
    updaterEndpoint: process.env.TAURI_UPDATER_ENDPOINT,
    accountId: process.env.CLOUDFLARE_R2_ACCOUNT_ID,
    bucket: process.env.CLOUDFLARE_R2_BUCKET,
    tag: process.env.RELEASE_TAG,
    packageDir: path.resolve(
      process.env.R2_RELEASE_PACKAGE ?? "release-package",
    ),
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
  });
  console.log("Uploaded Orbis signed updater bundles and latest.json to R2.");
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
