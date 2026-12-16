#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createWriteStream } from "node:fs";
import {
  mkdir,
  mkdtemp,
  readFile,
  readdir,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { Transform } from "node:stream";
import { pipeline } from "node:stream/promises";
import { fileURLToPath } from "node:url";
import { normalizeUpdaterEndpoint } from "../apps/desktop/scripts/prepare-tauri-updater-config.mjs";

export const desktopTargets = [
  {
    target: "windows-x86_64",
    platform: "windows",
    architecture: "x86_64",
    pattern: /-setup\.exe$/,
  },
  {
    target: "darwin-aarch64",
    platform: "macos",
    architecture: "aarch64",
    pattern: /\.app\.tar\.gz$/,
  },
  {
    target: "linux-x86_64",
    platform: "linux",
    architecture: "x86_64",
    pattern: /\.AppImage$/,
    optional: true,
  },
];

const matchesVersion = (manifest, version) =>
  String(manifest?.version ?? "").replace(/^v/, "") === version;

export function desktopArtifactEntries(manifest, version, endpoint) {
  if (!matchesVersion(manifest, version)) {
    throw new Error(
      `Updater manifest does not match desktop version ${version}.`,
    );
  }
  if (!manifest.notes?.trim())
    throw new Error("Updater manifest is missing release notes.");
  const directory = new URL(`releases/v${version}/desktop/`, endpoint);
  const legacyDirectory = new URL(`releases/v${version}/`, endpoint);
  return desktopTargets.flatMap((target) => {
    const entry = manifest.platforms?.[target.target];
    if (!entry && target.optional) return [];
    const url = new URL(entry?.url ?? "", directory);
    const name = decodeURIComponent(url.pathname.split("/").at(-1));
    const matchesDesktopUrl = url.href === new URL(name, directory).href;
    const matchesLegacyUrl = url.href === new URL(name, legacyDirectory).href;
    if (
      typeof entry?.signature !== "string" ||
      !entry.signature.trim() ||
      !/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(name) ||
      !target.pattern.test(name) ||
      (!matchesDesktopUrl && !matchesLegacyUrl)
    ) {
      throw new Error(
        `Invalid signed artifact for ${target.target} in ${version}.`,
      );
    }
    return [
      { ...target, url: url.href, name, signature: entry.signature.trim() },
    ];
  });
}

function github(args) {
  return execFileSync("gh", args, { encoding: "utf8", timeout: 120_000 });
}

async function recoverLegacyManifest(version) {
  const repo = process.env.GITHUB_REPOSITORY;
  if (!repo || !process.env.GH_TOKEN) return null;
  const prefix = `desktop-windows-x86_64-${version}`;
  const artifacts = JSON.parse(
    github([
      "api",
      "--method",
      "GET",
      `repos/${repo}/actions/artifacts`,
      "-f",
      `name=${prefix}`,
    ]),
  ).artifacts;
  for (const artifact of artifacts) {
    if (artifact.expired || artifact.name !== prefix) continue;
    const runId = String(artifact.workflow_run?.id ?? "");
    if (!/^\d+$/.test(runId)) continue;
    const run = JSON.parse(
      github(["api", `repos/${repo}/actions/runs/${runId}`]),
    );
    if (
      run.path !== ".github/workflows/release.yml" ||
      run.conclusion !== "success"
    )
      continue;
    const dir = await mkdtemp(path.join(tmpdir(), "orbis-release-metadata-"));
    try {
      github([
        "run",
        "download",
        runId,
        "--repo",
        repo,
        "--pattern",
        `desktop-*-${version}`,
        "--dir",
        dir,
      ]);
      const manifests = await Promise.all(
        (await readdir(dir)).map(async (name) => {
          try {
            return JSON.parse(
              await readFile(path.join(dir, name, "latest.json"), "utf8"),
            );
          } catch (error) {
            if (error.code !== "ENOENT") throw error;
            return null;
          }
        }),
      );
      const signed = manifests.filter(Boolean);
      if (
        !signed.length ||
        signed.some((value) => !matchesVersion(value, version))
      )
        continue;
      const manifest = { ...signed[0], platforms: {} };
      for (const entry of signed) {
        if (entry.notes?.trim() !== manifest.notes?.trim()) {
          throw new Error(
            `Archived updater manifests disagree for ${version}.`,
          );
        }
        for (const [target, value] of Object.entries(entry.platforms ?? {})) {
          if (manifest.platforms[target])
            throw new Error(`Duplicate archived platform ${target}.`);
          manifest.platforms[target] = value;
        }
      }
      return manifest;
    } finally {
      await rm(dir, { recursive: true, force: true });
    }
  }
  return null;
}

export async function downloadDesktopRelease({
  version,
  updaterEndpoint,
  artifactDir,
  fetcher = fetch,
  recover = recoverLegacyManifest,
}) {
  if (!/^\d+\.\d+\.\d+$/.test(version ?? ""))
    throw new Error("Expected a desktop release version.");
  if (!artifactDir) throw new Error("RELEASE_ARTIFACT_DIR is required.");
  const endpoint = normalizeUpdaterEndpoint(updaterEndpoint);
  const directory = new URL(`releases/v${version}/desktop/`, endpoint);
  const legacyDirectory = new URL(`releases/v${version}/`, endpoint);
  async function get(url, optional = false) {
    const response = await fetcher(url, {
      redirect: "error",
      signal: AbortSignal.timeout(300_000),
    });
    if (optional && response.status === 404) return null;
    if (!response.ok)
      throw new Error(`R2 returned HTTP ${response.status} for ${url}.`);
    return response;
  }

  const tagged =
    (await get(new URL("latest.json", directory), true)) ??
    (await get(new URL("latest.json", legacyDirectory), true));
  const legacy = tagged ? null : await (await get(endpoint, true))?.json();
  const manifest = tagged
    ? await tagged.json()
    : matchesVersion(legacy, version)
      ? legacy
      : await recover(version);
  if (!manifest) {
    throw new Error(
      `Signed metadata for v${version} is unavailable in R2 or in retained desktop build artifacts.`,
    );
  }

  const entries = desktopArtifactEntries(manifest, version, endpoint);
  const checksums = new Map();
  const checksumResponse = await get(new URL("SHA256SUMS.txt", directory));
  for (const line of (await checksumResponse.text()).split(/\r?\n/)) {
    const match = /^([0-9a-f]{64}) [ *](\S+)$/i.exec(line);
    if (match) {
      if (checksums.has(match[2]))
        throw new Error(`Duplicate digest for ${match[2]}.`);
      checksums.set(match[2], match[1].toLowerCase());
    }
  }

  await mkdir(artifactDir, { recursive: true });
  for (const entry of entries) {
    const expected = checksums.get(entry.name);
    if (!expected) throw new Error(`Missing SHA-256 digest for ${entry.name}.`);
    const response = await get(entry.url);
    const hash = createHash("sha256");
    const digest = new Transform({
      transform(chunk, _encoding, done) {
        hash.update(chunk);
        done(null, chunk);
      },
    });
    const destination = path.join(artifactDir, entry.name);
    try {
      await pipeline(response.body, digest, createWriteStream(destination));
      if (hash.digest("hex") !== expected)
        throw new Error(`SHA-256 mismatch for ${entry.name}.`);
    } catch (error) {
      await rm(destination, { force: true });
      throw error;
    }
  }
  await writeFile(
    path.join(artifactDir, "latest.json"),
    JSON.stringify(manifest),
  );
  console.log(
    `Verified ${entries.length} signed desktop updater bundles in R2 for v${version}.`,
  );
}

if (
  process.argv[1] &&
  fileURLToPath(import.meta.url) === path.resolve(process.argv[1])
) {
  await downloadDesktopRelease({
    version: process.env.RELEASE_VERSION,
    updaterEndpoint: process.env.TAURI_UPDATER_ENDPOINT,
    artifactDir: process.env.RELEASE_ARTIFACT_DIR,
  });
}
