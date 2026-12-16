import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { syncMulverseRelease } from "./sync-mulverse-release.mjs";
import { downloadDesktopRelease } from "./download-desktop-release-r2.mjs";

const origin = "https://updates.mulverse.com";
const endpoint = `${origin}/orbis/latest.json`;
const version = "1.2.3";
const directory = `/orbis/releases/v${version}/desktop`;
const windows = "Orbis-setup.exe";
const mac = "Orbis.app.tar.gz";
const linux = "Orbis.AppImage";
const files = [windows, mac, linux];
const makeEntry = (name) => ({
  url: `${origin}${directory}/${name}`,
  signature: `signature-${name}`,
});
const manifest = {
  version,
  notes: "Release notes",
  platforms: {
    "windows-x86_64": makeEntry(windows),
    "darwin-aarch64": makeEntry(mac),
    "linux-x86_64": makeEntry(linux),
  },
};
const sums = files
  .map((name) => `${createHash("sha256").update(name).digest("hex")}  ${name}`)
  .join("\n");

async function withRelease(t, overrides = {}) {
  const artifactDir = await mkdtemp(
    path.join(tmpdir(), "orbis-r2-download-test-"),
  );
  t.after(() => rm(artifactDir, { recursive: true, force: true }));
  const requests = [];
  const bodies = new Map([
    [`${directory}/latest.json`, JSON.stringify(manifest)],
    [`${directory}/SHA256SUMS.txt`, sums],
    ...files.map((name) => [`${directory}/${name}`, name]),
    ...Object.entries(overrides),
  ]);
  return {
    artifactDir,
    requests,
    run: (recover = async () => null) =>
      downloadDesktopRelease({
        version,
        updaterEndpoint: endpoint,
        artifactDir,
        recover,
        fetcher: async (url) => {
          const pathname = new URL(url).pathname;
          requests.push(pathname);
          const body = bodies.get(pathname);
          return new Response(body, { status: body == null ? 404 : 200 });
        },
      }),
  };
}

test("downloads the tagged manifest and checks all signed platforms without using latest", async (t) => {
  const context = await withRelease(t);
  await context.run();
  assert.deepEqual(context.requests, [
    `${directory}/latest.json`,
    `${directory}/SHA256SUMS.txt`,
    ...files.map((name) => `${directory}/${name}`),
  ]);
  assert.equal(
    await readFile(path.join(context.artifactDir, linux), "utf8"),
    linux,
  );
});

test("recovers historical metadata while continuing to read binaries from the requested R2 tag", async (t) => {
  const context = await withRelease(t, {
    [`${directory}/latest.json`]: null,
    "/orbis/latest.json": JSON.stringify({ ...manifest, version: "1.2.4" }),
  });
  await context.run(async (requested) => {
    assert.equal(requested, version);
    return manifest;
  });
  assert.equal(context.requests.at(-1), `${directory}/${linux}`);
});

test("rejects corrupt artifacts and versions pointing outside the requested tag", async (t) => {
  const corrupt = await withRelease(t, {
    [`${directory}/${windows}`]: "tampered",
  });
  await assert.rejects(corrupt.run(), /SHA-256 mismatch/);
  const wrongTag = await withRelease(t, {
    [`${directory}/latest.json`]: JSON.stringify({
      ...manifest,
      platforms: {
        ...manifest.platforms,
        "windows-x86_64": {
          ...makeEntry(windows),
          url: `${origin}/orbis/releases/v1.2.4/desktop/${windows}`,
        },
      },
    }),
  });
  await assert.rejects(wrongTag.run(), /Invalid signed artifact/);
  assert.equal(wrongTag.requests.length, 1);
});

test("registers the verified release against the Mulverse applications API", async (t) => {
  const context = await withRelease(t);
  await context.run();
  const records = [];
  const application = "00000000-0000-4000-8000-000000000001";
  const release = {
    id: "release",
    application_id: application,
    channel_id: "stable",
    version,
    release_notes: manifest.notes,
    status: "draft",
  };
  const catalog = `/api/v1/admin/applications/${application}`;
  let isPublished = false;
  const fetcher = async (url, options) => {
    const route = new URL(url).pathname;
    assert.equal(options.headers.Authorization, "Bearer mock-token");
    if (route === catalog + "/channels")
      return Response.json([
        {
          id: "stable",
          application_id: application,
          status: "active",
          stable_key: "stable",
        },
      ]);
    if (route === catalog + "/releases") {
      if (!options.method)
        return Response.json(
          isPublished ? [{ ...release, status: "published" }] : [],
        );
      assert.equal(JSON.parse(options.body).channel_id, "stable");
      return Response.json(release, { status: 201 });
    }
    if (route === "/api/v1/admin/releases/release/artifacts") {
      if (!options.method) return Response.json(records);
      assert.equal(
        isPublished,
        false,
        "retry should reuse previously registered artifacts",
      );
      const record = { ...JSON.parse(options.body), status: "available" };
      assert.ok(record.storage_path.startsWith(origin + directory + "/"));
      records.push(record);
      return Response.json(record, { status: 201 });
    }
    if (route === "/api/v1/admin/releases/release/publish") {
      assert.equal(isPublished, false, "retry should not republish");
      assert.deepEqual(
        records.map((item) => item.platform),
        ["windows", "macos", "linux"],
      );
      isPublished = true;
      return Response.json({ ...release, status: "published" });
    }
    assert.fail(`Unexpected route ${route}`);
  };
  const config = {
    version,
    artifactDir: context.artifactDir,
    apiBaseUrl: "https://platform.example.com",
    apiToken: "mock-token",
    applicationId: application,
    fetcher,
  };
  await syncMulverseRelease(config);
  assert.equal(isPublished, true);
  await syncMulverseRelease(config);
  assert.equal(records.length, 3);
});

test("publishes a single Orbis release after every component is available", async (t) => {
  const { artifactDir } = await withRelease(t);
  const artifacts = [];
  let hasMobile = false;
  let release;
  let publishCount = 0;
  const apiBaseUrl = "https://platform.example.com";
  const apiRoot = "/api/v1/admin/applications/orbis";

  async function fetcher(url, options) {
    const { origin: host, pathname } = new URL(url);
    if (host === origin) {
      assert.equal(options.headers, undefined);
      if (pathname === `${directory}/latest.json`)
        return Response.json(manifest);
      if (pathname === `${directory}/SHA256SUMS.txt`) return new Response(sums);
      const fileName = pathname.split("/").at(-1);
      if (
        files.includes(fileName) ||
        pathname.startsWith(`/orbis/releases/v${version}/cli/`)
      )
        return new Response(fileName);

      const folder = pathname.split("/")[4];
      const application = folder === "docker" ? "api" : folder;
      if (application === "mobile" && !hasMobile)
        return new Response(null, { status: 404 });
      assert.ok(["mobile", "web", "api"].includes(application));
      const mobile = application === "mobile";
      const name = mobile ? `Orbis-Android-${version}.apk` : "image.json";
      return Response.json({
        application,
        version,
        artifact: {
          fileName: name,
          platform: mobile ? "android" : "oci",
          architecture: mobile ? "universal" : "multiarch",
          downloadUrl: new URL(name, url).href,
          checksum: "b".repeat(64),
          size: 100,
          signature: null,
        },
      });
    }

    assert.equal(host, apiBaseUrl);
    assert.equal(options.headers.Authorization, "Bearer test");
    if (pathname === `${apiRoot}/channels`)
      return Response.json([
        {
          id: "stable",
          stable_key: "stable",
          application_id: "orbis",
          status: "active",
        },
      ]);
    if (pathname === `${apiRoot}/releases`) {
      if (!options.method) return Response.json(release ? [release] : []);
      assert.equal(release, undefined);
      const body = JSON.parse(options.body);
      assert.equal(body.release_notes, manifest.notes);
      release = {
        ...body,
        id: "release",
        application_id: "orbis",
        status: "draft",
      };
      return Response.json(release, { status: 201 });
    }
    if (pathname === "/api/v1/admin/releases/release/artifacts") {
      if (!options.method) return Response.json(artifacts);
      const artifact = {
        ...JSON.parse(options.body),
        status: "available",
        id: artifacts.length + 1,
      };
      artifacts.push(artifact);
      return Response.json(artifact, { status: 201 });
    }
    if (pathname === "/api/v1/admin/releases/release/publish") {
      assert.equal(artifacts.length, 8);
      assert.deepEqual(
        JSON.parse(options.body).artifact_ids,
        artifacts.map((artifact) => artifact.id),
      );
      publishCount++;
      release.status = "published";
      return Response.json(release);
    }
    assert.fail(`Unexpected request: ${url}`);
  }

  const config = {
    version,
    endpoint,
    artifactDir,
    apiBaseUrl,
    apiToken: "test",
    applicationId: "orbis",
    fetcher,
    triggerComponent: "desktop",
  };
  await syncMulverseRelease(config);
  assert.equal(release, undefined);
  await assert.rejects(
    syncMulverseRelease({ ...config, requireComplete: true }),
    /waiting.*mobile/,
  );
  hasMobile = true;
  await syncMulverseRelease({ ...config, triggerComponent: "mobile" });
  await syncMulverseRelease({ ...config, requireComplete: true });
  assert.equal(publishCount, 1);
  assert.equal(artifacts.length, 8);
  assert.deepEqual(
    artifacts
      .filter((artifact) => artifact.platform === "oci")
      .map((artifact) => artifact.component),
    ["web", "api"],
  );
  assert.deepEqual(
    artifacts
      .filter((artifact) => artifact.platform === "windows")
      .map((artifact) => artifact.component),
    ["desktop", "cli"],
  );
});
