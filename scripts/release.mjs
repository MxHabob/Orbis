#!/usr/bin/env node
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { validateReleaseNotes } from "./release-notes.mjs";

const rootDir = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "..",
);
const scriptsDir = path.join(rootDir, "scripts");

const RELEASE_FILES = [
  "apps/api-rust/package.json",
  "apps/api-rust/Cargo.lock",
  "apps/api-rust/crates/orbis-app/Cargo.toml",
  "apps/api-rust/crates/orbis-cli/Cargo.toml",
  "apps/api-rust/crates/orbis-server/Cargo.toml",
  "apps/desktop/package.json",
  "apps/web/package.json",
  "apps/mobile/package.json",
  "apps/mobile/app.json",
  "apps/desktop/src-tauri/Cargo.toml",
  "apps/desktop/src-tauri/Cargo.lock",
  "apps/desktop/src-tauri/tauri.conf.json",
  "apps/desktop/src-tauri/tauri.staging.conf.json",
  "apps/desktop/src-tauri/release-notes.json",
  "bun.lock",
];

function git(args, options = {}) {
  const output = execFileSync("git", args, {
    cwd: rootDir,
    encoding: "utf8",
    stdio: options.stdio ?? "pipe",
  });
  return (output ?? "").trim();
}

function runScript(script, forwardedArgs) {
  execFileSync(
    process.execPath,
    [path.join(scriptsDir, script), ...forwardedArgs],
    { cwd: rootDir, stdio: "inherit" },
  );
}

function printHelp() {
  console.log(`Orbis Release CLI

Usage:
  bun run release prepare [patch|minor|major|x.y.z] [--dry-run]
  bun run release notes [--force]
  bun run release commit
  bun run release solver <patch|minor|major|x.y.z> [--dry-run]
  bun run release ministry [patch|minor|major|x.y.z] [--dry-run]

Shortcuts:
  bun run release:prepare ...
  bun run release:notes ...
  bun run release:commit
  bun run release:solver ...
  bun run release:ministry ...`);
}

function prepareRelease(args) {
  if (args.some((arg) => arg.startsWith("--") && arg !== "--dry-run")) {
    throw new Error(
      "Supported option: --dry-run. Otherwise provide patch, minor, major, or a SemVer version.",
    );
  }
  const versionArgs = args.filter((arg) => arg !== "--dry-run");
  if (versionArgs.length > 1) {
    throw new Error(
      "Provide one version bump type or one explicit SemVer version.",
    );
  }

  if (args.includes("--dry-run")) {
    runScript("release-version.mjs", [...versionArgs, "--dry-run"]);
    return;
  }

  if (git(["status", "--porcelain"])) {
    throw new Error(
      "Release preparation requires a clean working tree. Commit or stash current changes first.",
    );
  }

  runScript("release-version.mjs", versionArgs);
  runScript("release-notes.mjs", []);
  console.log(
    "Review and complete releases/vX.Y.Z.md, add versioned images/resources, then run bun run release:commit.",
  );
}

function commitRelease() {
  const { version } = JSON.parse(
    fs.readFileSync(path.join(rootDir, "apps/desktop/package.json"), "utf8"),
  );
  const tag = `v${version}`;
  const notesPath = path.join(rootDir, "releases", `${tag}.md`);
  const notes = fs.readFileSync(notesPath, "utf8");
  validateReleaseNotes(
    notes,
    `Release notes at ${path.relative(rootDir, notesPath)}`,
  );

  if (git(["tag", "--list", tag])) {
    throw new Error(`Tag ${tag} already exists.`);
  }
  if (git(["diff", "--cached", "--name-only"])) {
    throw new Error(
      "The Git index has staged changes. Commit or unstage them before preparing a release commit.",
    );
  }

  git(["add", "--", ...RELEASE_FILES, path.relative(rootDir, notesPath)]);
  if (git(["diff", "--cached", "--name-only"])) {
    git(
      [
        "commit",
        "-m",
        `chore(release): ${tag}`,
        "-m",
        "Co-authored-by: Copilot <223556219+Copilot@users.noreply.github.com>",
      ],
      { stdio: "inherit" },
    );
  }

  const releaseCommit =
    git(["log", "--format=%H%x1f%s", "HEAD"])
      .split(/\r?\n/)
      .map((record) => record.split("\x1f"))
      .find(([, subject]) => subject === `chore(release): ${tag}`)?.[0] ?? null;

  if (!releaseCommit) {
    throw new Error(
      `No release changes are staged, and no release commit for ${tag} exists in the current branch.`,
    );
  }

  git(["tag", "-a", tag, releaseCommit, "-m", `Orbis ${tag}`], {
    stdio: "inherit",
  });
  console.log(
    `Created release commit and annotated tag ${tag}. Push the commit and tag to trigger CI.`,
  );
}

function parseSolverSemver(tag) {
  const match = /^solver-v(\d+)\.(\d+)\.(\d+)$/.exec(tag);
  return match ? match.slice(1).map(Number) : null;
}

function releaseSolver(args) {
  const dryRun = args.includes("--dry-run");
  const target = args.find((arg) => !arg.startsWith("--"));

  let version;
  if (target && ["patch", "minor", "major"].includes(target)) {
    const tags = git(["tag", "--list", "solver-v*"])
      .split(/\r?\n/)
      .map((t) => parseSolverSemver(t.trim()))
      .filter(Boolean)
      .sort((a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2]);
    const [maj, min, pat] = tags.at(-1) ?? [1, 0, 0];
    version =
      target === "major"
        ? `${maj + 1}.0.0`
        : target === "minor"
          ? `${maj}.${min + 1}.0`
          : `${maj}.${min}.${pat + 1}`;
  } else {
    const clean = (target ?? "").replace(/^solver-v|^v/, "");
    if (!/^\d+\.\d+\.\d+$/.test(clean)) {
      throw new Error(
        "Usage: bun run release:solver <patch|minor|major|x.y.z> [--dry-run]",
      );
    }
    version = clean;
  }

  const tag = `solver-v${version}`;
  if (git(["tag", "--list", tag])) {
    throw new Error(`Tag ${tag} already exists locally.`);
  }

  if (dryRun) {
    console.log(`[dry-run] Would create independent solver tag: ${tag}`);
    return;
  }

  git(["tag", "-a", tag, "-m", `Orbis Solver ${version}`], {
    stdio: "inherit",
  });
  console.log(
    `Created independent solver tag ${tag}. Push with: git push origin ${tag}`,
  );
}

function parseMinistrySemver(tag) {
  const match = /^ministry-v(\d+)\.(\d+)\.(\d+)$/.exec(tag);
  return match ? match.slice(1).map(Number) : null;
}

function releaseMinistry(args) {
  const dryRun = args.includes("--dry-run");
  const target = args.find((arg) => !arg.startsWith("--")) ?? "patch";

  let version;
  if (["patch", "minor", "major"].includes(target)) {
    const tags = git(["tag", "--list", "ministry-v*"])
      .split(/\r?\n/)
      .map((t) => parseMinistrySemver(t.trim()))
      .filter(Boolean)
      .sort((a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2]);
    if (tags.length === 0) {
      version = "1.0.0";
    } else {
      const [maj, min, pat] = tags.at(-1);
      version =
        target === "major"
          ? `${maj + 1}.0.0`
          : target === "minor"
            ? `${maj}.${min + 1}.0`
            : `${maj}.${min}.${pat + 1}`;
    }
  } else {
    const clean = target.replace(/^ministry-v|^v/, "");
    if (!/^\d+\.\d+\.\d+$/.test(clean)) {
      throw new Error(
        "Usage: bun run release:ministry [patch|minor|major|x.y.z] [--dry-run]",
      );
    }
    version = clean;
  }

  const tag = `ministry-v${version}`;
  if (git(["tag", "--list", tag])) {
    throw new Error(`Tag ${tag} already exists locally.`);
  }

  if (dryRun) {
    console.log(`[dry-run] Would prepare and tag Ministry release: ${tag}`);
    return;
  }

  const ministryFiles = [
    "apps/ministry/api/Cargo.toml",
    "apps/ministry/web/package.json",
    "apps/ministry/desktop/package.json",
    "apps/ministry/desktop/src-tauri/Cargo.toml",
    "apps/ministry/desktop/src-tauri/tauri.conf.json",
  ];

  for (const rel of ministryFiles) {
    const full = path.join(rootDir, rel);
    const raw = fs.readFileSync(full, "utf8");
    const updated = rel.endsWith(".toml")
      ? raw.replace(/^(version\s*=\s*")([^"]+)(")/m, `$1${version}$3`)
      : raw.replace(/("version"\s*:\s*")([^"]+)(")/, `$1${version}$3`);
    fs.writeFileSync(full, updated, "utf8");
  }

  git(["add", "--", ...ministryFiles]);
  if (git(["diff", "--cached", "--name-only"])) {
    git(["commit", "-m", `chore(release): ${tag}`], { stdio: "inherit" });
  }

  git(["tag", "-a", tag, "-m", `Orbis Ministry ${version}`], {
    stdio: "inherit",
  });
  console.log(
    `Created independent Ministry release tag ${tag}. Push with: git push origin ${tag}`,
  );
}

function main() {
  const [command, ...rest] = process.argv.slice(2);
  switch (command) {
    case "prepare":
      prepareRelease(rest);
      break;
    case "notes":
      runScript("release-notes.mjs", rest);
      break;
    case "commit":
      commitRelease();
      break;
    case "solver":
      releaseSolver(rest);
      break;
    case "ministry":
      releaseMinistry(rest);
      break;
    case undefined:
    case "help":
    case "--help":
    case "-h":
      printHelp();
      break;
    default:
      throw new Error(
        `Unknown release command "${command}". Run "bun run release --help" for usage.`,
      );
  }
}

try {
  main();
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
