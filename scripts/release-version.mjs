#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const rootDir = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
);
const paths = {
  apiPackage: "apps/api-rust/package.json",
  apiAppCargo: "apps/api-rust/crates/orbis-app/Cargo.toml",
  apiCliCargo: "apps/api-rust/crates/orbis-cli/Cargo.toml",
  apiServerCargo: "apps/api-rust/crates/orbis-server/Cargo.toml",
  apiCargoLock: "apps/api-rust/Cargo.lock",
  desktopPackage: "apps/desktop/package.json",
  webPackage: "apps/web/package.json",
  mobilePackage: "apps/mobile/package.json",
  mobileConfig: "apps/mobile/app.json",
  cargo: "apps/desktop/src-tauri/Cargo.toml",
  cargoLock: "apps/desktop/src-tauri/Cargo.lock",
  tauri: "apps/desktop/src-tauri/tauri.conf.json",
  staging: "apps/desktop/src-tauri/tauri.staging.conf.json",
  lockfile: "bun.lock",
};

function absolute(relativePath) {
  return path.join(rootDir, relativePath);
}

function read(relativePath) {
  return fs.readFileSync(absolute(relativePath), "utf8");
}

function parseSemver(value) {
  const match = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(value);
  if (!match)
    throw new Error(
      `Expected a stable SemVer version (x.y.z), received "${value}".`,
    );
  return match.slice(1).map(Number);
}

function versionFromCargo(source) {
  const match = /^\[package\][\s\S]*?^version\s*=\s*"([^"]+)"/m.exec(source);
  if (!match)
    throw new Error(
      "Could not read [package].version from desktop Cargo.toml.",
    );
  return match[1];
}

function versionFromCargoLock(source, packageName) {
  const escapedName = packageName.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = new RegExp(
    `^\\[\\[package\\]\\]\\r?\\nname = "${escapedName}"\\r?\\nversion = "([^"]+)"`,
    "m",
  ).exec(source);
  if (!match)
    throw new Error(
      `Could not read ${packageName} package version from Cargo.lock.`,
    );
  return match[1];
}

function replaceCargoLockPackageVersion(source, packageName, version) {
  const escapedName = packageName.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return replaceVersion(
    source,
    new RegExp(
      `(^\\[\\[package\\]\\]\\r?\\nname = "${escapedName}"\\r?\\nversion = ")([^"]+)(")`,
      "m",
    ),
    version,
    `${packageName} Cargo.lock package`,
  );
}

function workspaceLockVersionPattern(workspace) {
  return new RegExp(
    String.raw`("apps/${workspace}":\s*\{\s*"name":\s*"@orbis/${workspace}",\s*"version":\s*")([^"]+)(")`,
  );
}

function versionFromLockfile(source, workspace) {
  const match = workspaceLockVersionPattern(workspace).exec(source);
  if (!match) {
    throw new Error(`Could not find @orbis/${workspace} in bun.lock.`);
  }
  return match[2];
}

function androidVersionCodeFromConfig(config) {
  const versionCode = config.expo?.android?.versionCode;
  if (!Number.isSafeInteger(versionCode) || versionCode < 1) {
    throw new Error(
      "Could not read a positive android.versionCode from apps/mobile/app.json.",
    );
  }
  return versionCode;
}

function replaceVersion(source, expression, version, label) {
  if (!expression.test(source))
    throw new Error(`Could not find ${label} version field.`);
  return source.replace(
    expression,
    (_match, prefix, _currentVersion, suffix) => `${prefix}${version}${suffix}`,
  );
}

function bump(currentVersion, level) {
  const [major, minor, patch] = parseSemver(currentVersion);
  if (level === "major") return `${major + 1}.0.0`;
  if (level === "minor") return `${major}.${minor + 1}.0`;
  if (level === "patch") return `${major}.${minor}.${patch + 1}`;
  throw new Error(
    `Unknown bump type "${level}". Use patch, minor, major, or an explicit x.y.z version.`,
  );
}

function compareVersions(left, right) {
  const a = parseSemver(left);
  const b = parseSemver(right);
  for (let index = 0; index < a.length; index += 1) {
    if (a[index] !== b[index]) return a[index] - b[index];
  }
  return 0;
}

function latestTaggedVersion() {
  const tags = execFileSync(
    "git",
    ["tag", "--list", "v[0-9]*", "--sort=-version:refname"],
    {
      cwd: rootDir,
      encoding: "utf8",
    },
  );
  return (
    tags
      .split(/\r?\n/)
      .map((tag) => tag.trim())
      .find((tag) => /^v\d+\.\d+\.\d+$/.test(tag))
      ?.slice(1) ?? null
  );
}

function main() {
  const args = process.argv.slice(2);
  const dryRun = args.includes("--dry-run");
  const requested = args.find((arg) => !arg.startsWith("--")) ?? "patch";
  const pkg = JSON.parse(read(paths.desktopPackage));
  const apiPkg = JSON.parse(read(paths.apiPackage));
  const currentVersion = pkg.version;
  const latestTag = latestTaggedVersion();
  const baselineVersion =
    latestTag && compareVersions(latestTag, currentVersion) > 0
      ? latestTag
      : currentVersion;
  const nextVersion = ["patch", "minor", "major"].includes(requested)
    ? bump(baselineVersion, requested)
    : requested.replace(/^v/, "");
  parseSemver(nextVersion);

  if (compareVersions(nextVersion, baselineVersion) <= 0) {
    throw new Error(
      `The new version ${nextVersion} must be greater than the current/latest tagged version ${baselineVersion}.`,
    );
  }
  const existingTag = execFileSync(
    "git",
    ["tag", "--list", `v${nextVersion}`],
    {
      cwd: rootDir,
      encoding: "utf8",
    },
  ).trim();
  if (existingTag)
    throw new Error(`Release tag v${nextVersion} already exists.`);

  const original = {
    apiPackage: read(paths.apiPackage),
    apiAppCargo: read(paths.apiAppCargo),
    apiCliCargo: read(paths.apiCliCargo),
    apiServerCargo: read(paths.apiServerCargo),
    apiCargoLock: read(paths.apiCargoLock),
    package: read(paths.desktopPackage),
    webPackage: read(paths.webPackage),
    mobilePackage: read(paths.mobilePackage),
    mobileConfig: read(paths.mobileConfig),
    cargo: read(paths.cargo),
    cargoLock: read(paths.cargoLock),
    tauri: read(paths.tauri),
    staging: read(paths.staging),
    lockfile: read(paths.lockfile),
  };
  const mobilePackage = JSON.parse(original.mobilePackage);
  const webPackage = JSON.parse(original.webPackage);
  const mobileConfig = JSON.parse(original.mobileConfig);
  parseSemver(apiPkg.version);
  const currentAndroidVersionCode = androidVersionCodeFromConfig(mobileConfig);
  const nextAndroidVersionCode = currentAndroidVersionCode + 1;
  if (
    !Number.isSafeInteger(nextAndroidVersionCode) ||
    nextAndroidVersionCode > 2_100_000_000
  ) {
    throw new Error(
      "The next Android versionCode exceeds Google's supported limit.",
    );
  }
  const versions = {
    package: pkg.version,
    webPackage: webPackage.version,
    webLockfile: versionFromLockfile(original.lockfile, "web"),
    mobilePackage: mobilePackage.version,
    mobileConfig: mobileConfig.expo?.version,
    cargo: versionFromCargo(original.cargo),
    cargoLock: versionFromCargoLock(original.cargoLock, "orbis-desktop"),
    tauri: JSON.parse(original.tauri).version,
    staging: JSON.parse(original.staging).version,
    lockfile: versionFromLockfile(original.lockfile, "desktop"),
    mobileLockfile: versionFromLockfile(original.lockfile, "mobile"),
  };
  if (Object.values(versions).some((version) => version !== currentVersion)) {
    throw new Error(
      `Version files are inconsistent: ${JSON.stringify(versions)}. Align them before bumping.`,
    );
  }

  const updated = {
    apiPackage: `${JSON.stringify({ ...apiPkg, version: nextVersion }, null, 2)}\n`,
    apiAppCargo: replaceVersion(
      original.apiAppCargo,
      /(^\[package\][\s\S]*?^version\s*=\s*")([^"]+)(")/m,
      nextVersion,
      "API application Cargo package",
    ),
    apiCliCargo: replaceVersion(
      original.apiCliCargo,
      /(^\[package\][\s\S]*?^version\s*=\s*")([^"]+)(")/m,
      nextVersion,
      "API CLI Cargo package",
    ),
    apiServerCargo: replaceVersion(
      original.apiServerCargo,
      /(^\[package\][\s\S]*?^version\s*=\s*")([^"]+)(")/m,
      nextVersion,
      "API server Cargo package",
    ),
    apiCargoLock: replaceCargoLockPackageVersion(
      replaceCargoLockPackageVersion(
        replaceCargoLockPackageVersion(
          original.apiCargoLock,
          "orbis-app",
          nextVersion,
        ),
        "orbis-cli",
        nextVersion,
      ),
      "orbis-server",
      nextVersion,
    ),
    desktopPackage: `${JSON.stringify({ ...pkg, version: nextVersion }, null, 2)}\n`,
    webPackage: `${JSON.stringify({ ...webPackage, version: nextVersion }, null, 2)}\n`,
    mobilePackage: `${JSON.stringify({ ...mobilePackage, version: nextVersion }, null, 2)}\n`,
    mobileConfig: `${JSON.stringify(
      {
        ...mobileConfig,
        expo: {
          ...mobileConfig.expo,
          version: nextVersion,
          android: {
            ...mobileConfig.expo.android,
            versionCode: nextAndroidVersionCode,
          },
        },
      },
      null,
      2,
    )}\n`,
    cargo: replaceVersion(
      original.cargo,
      /(^\[package\][\s\S]*?^version\s*=\s*")([^"]+)(")/m,
      nextVersion,
      "Cargo package",
    ),
    cargoLock: replaceCargoLockPackageVersion(
      replaceCargoLockPackageVersion(
        replaceCargoLockPackageVersion(
          original.cargoLock,
          "orbis-server",
          nextVersion,
        ),
        "orbis-app",
        nextVersion,
      ),
      "orbis-desktop",
      nextVersion,
    ),
    tauri: `${JSON.stringify({ ...JSON.parse(original.tauri), version: nextVersion }, null, 2)}\n`,
    staging: `${JSON.stringify({ ...JSON.parse(original.staging), version: nextVersion }, null, 2)}\n`,
    lockfile: ["api-rust", "desktop", "mobile", "web"].reduce(
      (source, workspace) =>
        replaceVersion(
          source,
          workspaceLockVersionPattern(workspace),
          nextVersion,
          `Bun lockfile ${workspace} workspace`,
        ),
      original.lockfile,
    ),
  };

  if (dryRun) {
    console.log(
      `Planned version bump: ${currentVersion} -> ${nextVersion}${latestTag ? ` (latest repository tag: v${latestTag})` : ""}`,
    );
    for (const relativePath of Object.values(paths))
      console.log(`- ${relativePath}`);
    return;
  }

  for (const [key, relativePath] of Object.entries(paths)) {
    fs.writeFileSync(absolute(relativePath), updated[key]);
  }
  console.log(
    `Updated the Orbis release version to ${nextVersion} in all manifests and the Bun lockfile.`,
  );
}

try {
  main();
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
