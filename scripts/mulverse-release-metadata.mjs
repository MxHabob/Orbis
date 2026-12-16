import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { mkdtemp, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { normalizeUpdaterEndpoint } from "../apps/desktop/scripts/prepare-tauri-updater-config.mjs";

const applications = {
  mobile: { platform: "android", architecture: "universal" },
  web: {
    platform: "oci",
    architecture: "multiarch",
    repository: "ghcr.io/mxhabob/orbis-web",
  },
  api: {
    platform: "oci",
    architecture: "multiarch",
    repository: "ghcr.io/mxhabob/orbis-api",
  },
};

function releaseLocation(application, version, endpoint) {
  if (
    !Object.hasOwn(applications, application) ||
    !/^\d+\.\d+\.\d+$/.test(version ?? "")
  ) {
    throw new Error(
      "Expected a mobile, web, or api release and a MAJOR.MINOR.PATCH version.",
    );
  }
  const folder = application === "api" ? "docker" : application;
  return new URL(
    `releases/v${version}/${folder}/`,
    normalizeUpdaterEndpoint(endpoint),
  );
}

export async function loadReleaseMetadata({
  application,
  version,
  endpoint,
  fetcher = fetch,
  allowMissing = false,
}) {
  const directory = releaseLocation(application, version, endpoint);
  const response = await fetcher(new URL("mulverse.json", directory), {
    redirect: "error",
    signal: AbortSignal.timeout(30_000),
  });
  if (allowMissing && response.status === 404) return null;
  if (!response.ok) {
    throw new Error(
      `Release metadata for ${application} v${version} is unavailable in R2 (HTTP ${response.status}).`,
    );
  }
  const metadata = await response.json();
  const target = applications[application];
  const artifact = metadata.artifact;
  const expectedName =
    application === "mobile" ? `Orbis-Android-${version}.apk` : "image.json";
  if (
    metadata.application !== application ||
    metadata.version !== version ||
    !artifact ||
    artifact.fileName !== expectedName ||
    artifact.downloadUrl !== new URL(expectedName, directory).href ||
    artifact.platform !== target.platform ||
    artifact.architecture !== target.architecture
  ) {
    throw new Error(
      "R2 metadata does not match the requested release and artifact.",
    );
  }
  return { releaseNotes: metadata.releaseNotes, artifacts: [artifact] };
}

export function ociDescriptor(application, version, digest) {
  const repository =
    Object.hasOwn(applications, application) &&
    applications[application].repository;
  if (!repository || !/^sha256:[0-9a-f]{64}$/.test(digest ?? "")) {
    throw new Error(
      "An OCI release requires a valid published image index digest.",
    );
  }
  return { version, image: `${repository}@${digest}` };
}

async function archiveRelease() {
  const application = process.env.RELEASE_APPLICATION;
  const version = process.env.RELEASE_VERSION;
  const directory = releaseLocation(
    application,
    version,
    process.env.TAURI_UPDATER_ENDPOINT,
  );
  const { CLOUDFLARE_R2_ACCOUNT_ID: account, CLOUDFLARE_R2_BUCKET: bucket } =
    process.env;
  if (
    !/^[a-f0-9]{32}$/i.test(account ?? "") ||
    !/^[a-z0-9][a-z0-9-]+$/.test(bucket ?? "")
  ) {
    throw new Error(
      "Valid Cloudflare R2 account and bucket settings are required.",
    );
  }
  const temp = await mkdtemp(path.join(tmpdir(), "orbis-release-metadata-"));
  try {
    const mobile = application === "mobile";
    const fileName = mobile ? `Orbis-Android-${version}.apk` : "image.json";
    const source = mobile ? process.env.RELEASE_APK : path.join(temp, fileName);
    if (!source) throw new Error("The signed Android APK is required.");
    if (!mobile) {
      const descriptor = ociDescriptor(
        application,
        version,
        process.env.RELEASE_IMAGE_DIGEST,
      );
      await writeFile(source, JSON.stringify(descriptor, null, 2) + "\n");
    }
    const hash = createHash("sha256");
    for await (const chunk of createReadStream(source)) hash.update(chunk);
    const size = (await stat(source)).size;
    if (!size) throw new Error("Release artifact is empty.");
    const { platform, architecture } = applications[application];

    function upload(local, name, contentType) {
      const key = new URL(name, directory).pathname.slice(1);
      execFileSync(
        "aws",
        [
          "s3",
          "cp",
          local,
          `s3://${bucket}/${key}`,
          "--endpoint-url",
          `https://${account}.r2.cloudflarestorage.com`,
          "--region",
          "auto",
          "--content-type",
          contentType,
          "--only-show-errors",
        ],
        { stdio: "inherit" },
      );
    }

    const metadata = {
      application,
      version,
      releaseNotes: `Orbis ${application} ${version}`,
      artifact: {
        fileName,
        platform,
        architecture,
        size,
        checksum: hash.digest("hex"),
        signature: null,
        downloadUrl: new URL(fileName, directory).href,
      },
    };
    const existing = await fetch(new URL("mulverse.json", directory), {
      redirect: "error",
      cache: "no-store",
      signal: AbortSignal.timeout(30_000),
    });
    if (existing.ok) {
      const current = await existing.json();
      if (JSON.stringify(current) !== JSON.stringify(metadata)) {
        throw new Error(
          `R2 already contains different artifacts for ${application} v${version}.`,
        );
      }
      return;
    }
    if (existing.status !== 404) {
      throw new Error(
        `Could not check the existing R2 release (HTTP ${existing.status}).`,
      );
    }

    const metadataPath = path.join(temp, "mulverse.json");
    await writeFile(metadataPath, JSON.stringify(metadata, null, 2) + "\n");
    // An earlier run may have uploaded the file but stopped before writing the record.
    const existingArtifact = await fetch(metadata.artifact.downloadUrl, {
      redirect: "error",
      cache: "no-store",
      signal: AbortSignal.timeout(300_000),
    });
    if (existingArtifact.ok) {
      const archivedHash = createHash("sha256");
      let archivedSize = 0;
      for await (const chunk of existingArtifact.body) {
        archivedHash.update(chunk);
        archivedSize += chunk.byteLength;
      }
      if (
        archivedSize !== size ||
        archivedHash.digest("hex") !== metadata.artifact.checksum
      ) {
        throw new Error(
          `The existing R2 file differs for ${application} v${version}.`,
        );
      }
    } else if (existingArtifact.status === 404) {
      upload(
        source,
        fileName,
        mobile ? "application/vnd.android.package-archive" : "application/json",
      );
    } else {
      throw new Error(
        `Could not check the existing R2 file (HTTP ${existingArtifact.status}).`,
      );
    }
    upload(metadataPath, "mulverse.json", "application/json");
    pruneOutdatedReleases({
      account,
      bucket,
      endpoint: process.env.TAURI_UPDATER_ENDPOINT,
      latestTag: `v${version}`,
    });
  } finally {
    await rm(temp, { recursive: true, force: true });
  }
}

export function selectPrunedReleasePrefixes(
  keys,
  releasePrefix,
  latestTag,
  rawRetained = process.env.R2_RETAINED_RELEASES,
) {
  const retained =
    rawRetained === undefined || rawRetained === "" ? 3 : Number(rawRetained);
  if (!Number.isInteger(retained) || retained < 1 || retained > 50) {
    throw new Error(
      `R2_RETAINED_RELEASES must be an integer between 1 and 50; got '${rawRetained}'.`,
    );
  }
  const semverRe = /^v(\d+)\.(\d+)\.(\d+)$/;
  const versions = new Set();
  for (const key of keys) {
    if (typeof key !== "string" || !key.startsWith(releasePrefix)) continue;
    const [tag] = key.slice(releasePrefix.length).split("/");
    if (semverRe.test(tag)) versions.add(tag);
  }
  if (!versions.has(latestTag)) return [];
  const sorted = [...versions].sort((a, b) => {
    const pa = a.match(semverRe).slice(1).map(Number);
    const pb = b.match(semverRe).slice(1).map(Number);
    for (let i = 0; i < 3; i += 1) {
      if (pa[i] !== pb[i]) return pb[i] - pa[i];
    }
    return 0;
  });
  if (sorted[0] !== latestTag) return [];
  return sorted.slice(retained).map((tag) => `${releasePrefix}${tag}/`);
}

function pruneOutdatedReleases({ account, bucket, endpoint, latestTag }) {
  const releasePrefix = new URL(
    "releases/",
    normalizeUpdaterEndpoint(endpoint),
  ).pathname.slice(1);
  const endpointUrl = `https://${account}.r2.cloudflarestorage.com`;
  const listJson = execFileSync(
    "aws",
    [
      "s3api",
      "list-objects-v2",
      "--bucket",
      bucket,
      "--prefix",
      releasePrefix,
      "--endpoint-url",
      endpointUrl,
      "--region",
      "auto",
      "--query",
      "Contents[].Key",
      "--output",
      "json",
    ],
    { encoding: "utf8" },
  );
  const keys = JSON.parse(listJson || "[]") ?? [];
  const prefixes = selectPrunedReleasePrefixes(keys, releasePrefix, latestTag);
  for (const prefix of prefixes) {
    execFileSync(
      "aws",
      [
        "s3",
        "rm",
        `s3://${bucket}/${prefix}`,
        "--recursive",
        "--endpoint-url",
        endpointUrl,
        "--region",
        "auto",
        "--only-show-errors",
      ],
      { stdio: "inherit" },
    );
  }
}

if (
  process.argv[1] &&
  fileURLToPath(import.meta.url) === path.resolve(process.argv[1])
) {
  await archiveRelease();
}
