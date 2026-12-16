import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { createUpdaterManifest } from "./create-tauri-updater-manifest.mjs";
import {
  createR2UploadPlan,
  planR2ReleasePrune,
  resolveRetainedReleaseCount,
} from "./upload-tauri-updater-r2.mjs";

const release = {
  updaterEndpoint: "https://updates.mulverse.com/orbis/latest.json",
  tag: "v1.2.3",
  version: "1.2.3",
  signature: " signed-signature \n",
  notes: "# Orbis v1.2.3\n\n## Summary\n\nMaintenance release.",
};

test("creates Windows updater metadata using the signed setup installer on R2", () => {
  assert.deepEqual(
    createUpdaterManifest({
      ...release,
      target: "x86_64-pc-windows-msvc",
      artifactName: "Orbis_1.2.3_x64-setup.exe",
    }),
    {
      version: "1.2.3",
      notes: "# Orbis v1.2.3\n\n## Summary\n\nMaintenance release.",
      platforms: {
        "windows-x86_64": {
          url: "https://updates.mulverse.com/orbis/releases/v1.2.3/desktop/Orbis_1.2.3_x64-setup.exe",
          signature: "signed-signature",
        },
      },
    },
  );
});

test("creates macOS updater metadata for the Apple Silicon archive", () => {
  const manifest = createUpdaterManifest({
    ...release,
    target: "aarch64-apple-darwin",
    artifactName: "Orbis.app.tar.gz",
  });

  assert.equal(
    manifest.platforms["darwin-aarch64"].url,
    "https://updates.mulverse.com/orbis/releases/v1.2.3/desktop/Orbis.app.tar.gz",
  );
});

test("normalizes cross-platform release note line endings", () => {
  const windowsNotes = release.notes.replace(/\n/g, "\r\n");
  const manifest = createUpdaterManifest({
    ...release,
    notes: windowsNotes,
    target: "x86_64-pc-windows-msvc",
    artifactName: "Orbis_1.2.3_x64-setup.exe",
  });

  assert.equal(manifest.notes, release.notes);
});

test("creates Linux updater metadata for the x86_64 AppImage", () => {
  const manifest = createUpdaterManifest({
    ...release,
    target: "x86_64-unknown-linux-gnu",
    artifactName: "Orbis-1.2.3-linux-x86_64.AppImage",
  });

  assert.equal(
    manifest.platforms["linux-x86_64"].url,
    "https://updates.mulverse.com/orbis/releases/v1.2.3/desktop/Orbis-1.2.3-linux-x86_64.AppImage",
  );
});

test("rejects unsupported targets and mismatched release versions", () => {
  assert.throws(
    () =>
      createUpdaterManifest({
        ...release,
        target: "aarch64-unknown-linux-gnu",
        artifactName: "Orbis.app.tar.gz",
      }),
    /Unsupported Tauri updater target/,
  );
  assert.throws(
    () =>
      createUpdaterManifest({
        ...release,
        version: "1.2.4",
        target: "aarch64-apple-darwin",
        artifactName: "Orbis.app.tar.gz",
      }),
    /Invalid release tag or version/,
  );
});

test("rejects invalid filenames and empty signatures", () => {
  assert.throws(
    () =>
      createUpdaterManifest({
        ...release,
        target: "aarch64-apple-darwin",
        artifactName: "../Orbis.app.tar.gz",
      }),
    /Invalid updater artifact name/,
  );
  assert.throws(
    () =>
      createUpdaterManifest({
        ...release,
        target: "aarch64-apple-darwin",
        artifactName: "Orbis.app.tar.gz",
        signature: " \n ",
      }),
    /Updater signature is missing/,
  );
  assert.throws(
    () =>
      createUpdaterManifest({
        ...release,
        target: "aarch64-apple-darwin",
        artifactName: "Orbis.app.tar.gz",
        notes: " \n ",
      }),
    /Release notes are missing/,
  );
});

test("plans Orbis R2 uploads under the isolated product prefix", () => {
  const packageDir = mkdtempSync(path.join(os.tmpdir(), "orbis-r2-release-"));
  const windowsName = "Orbis-1.2.3-windows-x86_64-setup.exe";
  const macName = "Orbis-1.2.3-macos-aarch64.app.tar.gz";
  const linuxName = "Orbis-1.2.3-linux-x86_64.AppImage";
  const windows = createUpdaterManifest({
    ...release,
    target: "x86_64-pc-windows-msvc",
    artifactName: windowsName,
  });

  test("keeps the newest three Orbis releases without touching AqarDesk", () => {
    const plan = planR2ReleasePrune({
      productPath: "/orbis",
      latestTag: "v1.1.10",
      keys: [
        "orbis/latest.json",
        "orbis/releases/v1.1.8/Orbis.exe",
        "orbis/releases/v1.1.10/Orbis.exe",
        "orbis/releases/v1.1.9/Orbis.exe",
        "orbis/releases/v1.1.7/Orbis.exe",
        "aqardesk/releases/v1.0.2/AqarDesk.exe",
      ],
    });
    assert.deepEqual(plan, [
      { tag: "v1.1.7", prefix: "orbis/releases/v1.1.7/" },
    ]);
  });

  test("keeps the newest three solver component releases with prefixed tags", () => {
    const plan = planR2ReleasePrune({
      productPath: "/orbis/solver",
      latestTag: "solver-v1.0.4",
      keys: [
        "orbis/solver/releases/solver-v1.0.1/solver.exe",
        "orbis/solver/releases/solver-v1.0.2/solver.exe",
        "orbis/solver/releases/solver-v1.0.3/solver.exe",
        "orbis/solver/releases/solver-v1.0.4/solver.exe",
      ],
    });
    assert.deepEqual(plan, [
      { tag: "solver-v1.0.1", prefix: "orbis/solver/releases/solver-v1.0.1/" },
    ]);
  });

  test("refuses to prune Orbis releases if the just-uploaded version is missing", () => {
    assert.throws(
      () =>
        planR2ReleasePrune({
          productPath: "/orbis",
          latestTag: "v1.1.10",
          keys: ["orbis/releases/v1.1.9/Orbis.exe"],
        }),
      /was not found in R2; refusing to prune/,
    );
  });
  const mac = createUpdaterManifest({
    ...release,
    target: "aarch64-apple-darwin",
    artifactName: macName,
  });
  const linux = createUpdaterManifest({
    ...release,
    target: "x86_64-unknown-linux-gnu",
    artifactName: linuxName,
  });
  const manifest = {
    ...windows,
    platforms: {
      ...windows.platforms,
      ...mac.platforms,
      ...linux.platforms,
    },
  };
  writeFileSync(path.join(packageDir, windowsName), "windows bundle");
  writeFileSync(path.join(packageDir, macName), "mac bundle");
  writeFileSync(path.join(packageDir, linuxName), "linux bundle");
  writeFileSync(path.join(packageDir, "latest.json"), JSON.stringify(manifest));

  try {
    const plan = createR2UploadPlan({
      updaterEndpoint: release.updaterEndpoint,
      accountId: "a".repeat(32),
      bucket: "mulverse-desktop-updates",
      tag: release.tag,
      packageDir,
    });
    assert.deepEqual(
      plan.map((item) => item.destination),
      [
        `s3://mulverse-desktop-updates/orbis/releases/${release.tag}/desktop/${windowsName}`,
        `s3://mulverse-desktop-updates/orbis/releases/${release.tag}/desktop/${macName}`,
        `s3://mulverse-desktop-updates/orbis/releases/${release.tag}/desktop/${linuxName}`,
        `s3://mulverse-desktop-updates/orbis/releases/${release.tag}/desktop/latest.json`,
        "s3://mulverse-desktop-updates/orbis/latest.json",
      ],
    );
    assert.equal(
      plan.at(-1).cacheControl,
      "no-cache, no-store, must-revalidate",
    );
  } finally {
    rmSync(packageDir, { recursive: true, force: true });
  }
});

test("validates R2 retention policy floor and uploads installers + downloads.json before latest.json", () => {
  assert.equal(resolveRetainedReleaseCount(undefined), 3);
  assert.equal(resolveRetainedReleaseCount("5"), 5);
  assert.throws(() => resolveRetainedReleaseCount("1"), /between 2 and 20/);
  assert.throws(() => resolveRetainedReleaseCount("0"), /between 2 and 20/);

  const packageDir = mkdtempSync(path.join(os.tmpdir(), "orbis-r2-full-"));
  const windowsName = "Orbis-1.2.3-windows-x86_64-setup.exe";
  const macUpdaterName = "Orbis-1.2.3-macos-aarch64.app.tar.gz";
  const macDmgName = "Orbis-1.2.3-macos-aarch64.dmg";
  const linuxAppImageName = "Orbis-1.2.3-linux-x86_64.AppImage";
  const linuxDebName = "Orbis-1.2.3-linux-x86_64.deb";

  const windows = createUpdaterManifest({
    ...release,
    target: "x86_64-pc-windows-msvc",
    artifactName: windowsName,
  });
  const mac = createUpdaterManifest({
    ...release,
    target: "aarch64-apple-darwin",
    artifactName: macUpdaterName,
  });
  const linux = createUpdaterManifest({
    ...release,
    target: "x86_64-unknown-linux-gnu",
    artifactName: linuxAppImageName,
  });
  const manifest = {
    ...windows,
    platforms: {
      ...windows.platforms,
      ...mac.platforms,
      ...linux.platforms,
    },
  };

  for (const name of [
    windowsName,
    macUpdaterName,
    macDmgName,
    linuxAppImageName,
    linuxDebName,
  ]) {
    writeFileSync(path.join(packageDir, name), `content-${name}`);
  }
  writeFileSync(path.join(packageDir, "SHA256SUMS.txt"), "deadbeef  file\n");
  writeFileSync(path.join(packageDir, "latest.json"), JSON.stringify(manifest));
  const downloadsManifestPath = path.join(packageDir, "downloads.json");

  try {
    const plan = createR2UploadPlan({
      updaterEndpoint: release.updaterEndpoint,
      accountId: "a".repeat(32),
      bucket: "mulverse-desktop-updates",
      tag: release.tag,
      packageDir,
      downloadsManifestPath,
    });
    const destinations = plan.map((item) => item.destination);
    assert.ok(
      destinations.includes(
        `s3://mulverse-desktop-updates/orbis/releases/${release.tag}/desktop/${macDmgName}`,
      ),
    );
    assert.ok(
      destinations.includes(
        `s3://mulverse-desktop-updates/orbis/releases/${release.tag}/desktop/${linuxDebName}`,
      ),
    );
    assert.ok(
      destinations.includes(
        `s3://mulverse-desktop-updates/orbis/releases/${release.tag}/desktop/SHA256SUMS.txt`,
      ),
    );
    assert.equal(
      destinations.at(-2),
      "s3://mulverse-desktop-updates/orbis/downloads.json",
    );
    assert.equal(
      destinations.at(-1),
      "s3://mulverse-desktop-updates/orbis/latest.json",
    );
    assert.equal(
      plan.at(-2).cacheControl,
      "no-cache, no-store, must-revalidate",
    );
    assert.equal(
      plan.at(-1).cacheControl,
      "no-cache, no-store, must-revalidate",
    );
  } finally {
    rmSync(packageDir, { recursive: true, force: true });
  }
});
