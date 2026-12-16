#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { normalizeUpdaterEndpoint } from "./prepare-tauri-updater-config.mjs";

const targetPlatforms = {
  "x86_64-pc-windows-msvc": {
    updaterPlatform: "windows-x86_64",
    artifactPattern: /-setup\.exe$/,
  },
  "aarch64-apple-darwin": {
    updaterPlatform: "darwin-aarch64",
    artifactPattern: /\.app\.tar\.gz$/,
  },
  "x86_64-unknown-linux-gnu": {
    updaterPlatform: "linux-x86_64",
    artifactPattern: /\.AppImage$/,
  },
};

export function createUpdaterManifest({
  updaterEndpoint,
  tag,
  version,
  target,
  artifactName,
  signature,
  notes,
}) {
  const platform = targetPlatforms[target];
  if (!platform) {
    throw new Error(`Unsupported Tauri updater target: ${target}.`);
  }
  const endpoint = normalizeUpdaterEndpoint(updaterEndpoint);
  if (!/^v\d+\.\d+\.\d+$/.test(tag ?? "") || tag !== `v${version}`) {
    throw new Error(`Invalid release tag or version: ${tag} (${version}).`);
  }
  if (
    typeof artifactName !== "string" ||
    !platform.artifactPattern.test(artifactName) ||
    /[\\/]/.test(artifactName)
  ) {
    throw new Error(
      `Invalid updater artifact name for ${platform.updaterPlatform}.`,
    );
  }
  if (typeof signature !== "string" || !signature.trim()) {
    throw new Error(`Updater signature is missing for ${artifactName}.`);
  }
  if (typeof notes !== "string" || !notes.trim()) {
    throw new Error(`Release notes are missing for ${tag}.`);
  }

  const latestUrl = new URL(endpoint);
  const productPath = latestUrl.pathname.replace(/\/latest\.json$/, "");
  const artifactUrl = new URL(
    `${productPath}/releases/${tag}/desktop/${encodeURIComponent(artifactName)}`,
    latestUrl.origin,
  ).toString();
  const normalizedNotes = notes.replace(/\r\n?/g, "\n").trim();

  return {
    version,
    notes: normalizedNotes,
    platforms: {
      [platform.updaterPlatform]: {
        url: artifactUrl,
        signature: signature.trim(),
      },
    },
  };
}

if (
  process.argv[1] &&
  path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)
) {
  const target = process.env.TAURI_UPDATER_TARGET;
  const platform = targetPlatforms[target];
  if (!platform) {
    throw new Error(
      `Unsupported Tauri updater target: ${target ?? "(missing)"}.`,
    );
  }

  const artifactDir = path.resolve(
    process.env.CI_ARTIFACT_DIR ?? "ci-artifacts",
  );
  const artifactNames = fs
    .readdirSync(artifactDir, { withFileTypes: true })
    .filter(
      (entry) => entry.isFile() && platform.artifactPattern.test(entry.name),
    )
    .map((entry) => entry.name);
  if (artifactNames.length !== 1) {
    throw new Error(
      `Expected one ${platform.updaterPlatform} updater artifact in ${artifactDir}; found ${artifactNames.length}.`,
    );
  }

  const [artifactName] = artifactNames;
  const signaturePath = path.join(artifactDir, `${artifactName}.sig`);
  if (!fs.statSync(signaturePath, { throwIfNoEntry: false })?.isFile()) {
    throw new Error(`Updater signature is missing: ${signaturePath}.`);
  }
  const releaseNotesPath = path.resolve(
    process.env.RELEASE_NOTES_PATH ??
      path.join(process.cwd(), "releases", `${process.env.RELEASE_TAG}.md`),
  );
  if (!fs.statSync(releaseNotesPath, { throwIfNoEntry: false })?.isFile()) {
    throw new Error(`Release notes file is missing: ${releaseNotesPath}.`);
  }

  const manifest = createUpdaterManifest({
    updaterEndpoint: process.env.TAURI_UPDATER_ENDPOINT,
    tag: process.env.RELEASE_TAG,
    version: process.env.RELEASE_VERSION,
    target,
    artifactName,
    signature: fs.readFileSync(signaturePath, "utf8"),
    notes: fs.readFileSync(releaseNotesPath, "utf8"),
  });

  if (target === "x86_64-unknown-linux-gnu") {
    const endpoint = normalizeUpdaterEndpoint(
      process.env.TAURI_UPDATER_ENDPOINT,
    );
    const latestUrl = new URL(endpoint);
    const productPath = latestUrl.pathname.replace(/\/latest\.json$/, "");
    const tag = process.env.RELEASE_TAG;

    manifest.platforms["linux-x86_64-appimage"] = {
      ...manifest.platforms["linux-x86_64"],
    };

    const debArtifactName = fs
      .readdirSync(artifactDir, { withFileTypes: true })
      .find((entry) => entry.isFile() && /\.deb$/.test(entry.name))?.name;
    if (debArtifactName) {
      const debSigPath = path.join(artifactDir, `${debArtifactName}.sig`);
      if (fs.statSync(debSigPath, { throwIfNoEntry: false })?.isFile()) {
        const debSig = fs.readFileSync(debSigPath, "utf8").trim();
        if (debSig) {
          manifest.platforms["linux-x86_64-deb"] = {
            url: new URL(
              `${productPath}/releases/${tag}/desktop/${encodeURIComponent(debArtifactName)}`,
              latestUrl.origin,
            ).toString(),
            signature: debSig,
          };
        }
      }
    }
  }

  fs.writeFileSync(
    path.join(artifactDir, "latest.json"),
    `${JSON.stringify(manifest, null, 2)}\n`,
    { flag: "wx" },
  );
  console.log(`Created updater metadata for ${target}.`);
}
