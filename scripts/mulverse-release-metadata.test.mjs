import assert from "node:assert/strict";
import test from "node:test";
import {
  loadReleaseMetadata,
  ociDescriptor,
} from "./mulverse-release-metadata.mjs";
import { syncMulverseRelease } from "./sync-mulverse-release.mjs";

const origin = "https://updates.mulverse.com";
const endpoint = `${origin}/orbis/latest.json`;
const version = "1.2.3";
const digest = `sha256:${"a".repeat(64)}`;

function metadata(application) {
  const mobile = application === "mobile";
  const fileName = mobile ? `Orbis-Android-${version}.apk` : "image.json";
  return {
    application,
    version,
    releaseNotes: "Release notes",
    artifact: {
      fileName,
      platform: mobile ? "android" : "oci",
      architecture: mobile ? "universal" : "multiarch",
      downloadUrl: `${origin}/orbis/releases/v${version}/${application === "api" ? "docker" : application}/${fileName}`,
      checksum: "a".repeat(64),
      size: 123,
      signature: null,
    },
  };
}

test("OCI references use the published digest and the application repository", () => {
  assert.deepEqual(ociDescriptor("web", version, digest), {
    version,
    image: `ghcr.io/mxhabob/orbis-web@${digest}`,
  });
  assert.equal(
    ociDescriptor("api", version, digest).image,
    `ghcr.io/mxhabob/orbis-api@${digest}`,
  );
  assert.throws(
    () => ociDescriptor("api", version, "latest"),
    /valid published image index digest/,
  );
});

test("release metadata rejects artifacts for a different version or application", async () => {
  const saved = metadata("mobile");
  saved.artifact.downloadUrl = saved.artifact.downloadUrl.replace(
    "v1.2.3",
    "v1.2.4",
  );
  await assert.rejects(
    loadReleaseMetadata({
      application: "mobile",
      version,
      endpoint,
      fetcher: async () => Response.json(saved),
    }),
    /does not match/,
  );
});

for (const application of ["mobile", "web", "api"]) {
  test(`${application} registers existing R2 links and can repeat without downloading or uploading binaries`, async () => {
    const saved = metadata(application);
    const catalog = `/api/v1/admin/applications/test-${application}`;
    const release = {
      id: "r1",
      version,
      release_notes: saved.releaseNotes,
      application_id: `test-${application}`,
      channel_id: "stable-id",
      status: "draft",
    };
    let published = false;
    const artifacts = [];
    let r2Reads = 0;

    const fetcher = async (url, options) => {
      const parsed = new URL(url);
      const route = parsed.pathname;
      if (parsed.origin === origin) {
        assert.equal(
          parsed.href,
          new URL("mulverse.json", saved.artifact.downloadUrl).href,
        );
        assert.equal(options.method, undefined);
        assert.equal(
          options.headers,
          undefined,
          "the API token must not be sent to R2",
        );
        r2Reads++;
        return Response.json(saved);
      }

      if (route === `${catalog}/channels`) {
        return Response.json([
          {
            id: "stable-id",
            application_id: release.application_id,
            stable_key: "stable",
            status: "active",
          },
        ]);
      }
      if (route === `${catalog}/releases`) {
        return options.method === "POST"
          ? Response.json(release, { status: 201 })
          : Response.json(
              published ? [{ ...release, status: "published" }] : [],
            );
      }
      if (route === "/api/v1/admin/releases/r1/artifacts") {
        if (!options.method) return Response.json(artifacts);
        assert.equal(options.headers["Content-Type"], "application/json");
        const record = JSON.parse(options.body);
        assert.deepEqual(record, {
          file_name: saved.artifact.fileName,
          storage_path: saved.artifact.downloadUrl,
          platform: saved.artifact.platform,
          architecture: saved.artifact.architecture,
          checksum_sha256: saved.artifact.checksum,
          file_size_bytes: saved.artifact.size,
          signature: null,
        });
        assert.equal(artifacts.length, 0);
        artifacts.push({ ...record, status: "available", id: "a1" });
        return Response.json(artifacts[0], { status: 201 });
      }
      if (route === "/api/v1/admin/releases/r1/publish") {
        assert.equal(published, false);
        published = true;
        return Response.json({ ...release, status: "published" });
      }
      assert.fail(`Unexpected request ${url}`);
    };

    const input = {
      version,
      endpoint,
      application,
      apiBaseUrl: "https://platform.example.com",
      apiToken: "fake-token",
      applicationId: release.application_id,
      fetcher,
    };
    await syncMulverseRelease(input);
    await syncMulverseRelease(input);
    assert.equal(artifacts.length, 1);
    assert.equal(r2Reads, 2);
    assert.equal(published, true);
  });
}
