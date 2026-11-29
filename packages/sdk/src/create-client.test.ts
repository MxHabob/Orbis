import assert from "node:assert/strict";
import { it } from "node:test";
import { createOrbisClient } from "./create-client.js";

it("keeps institution endpoints, authorization, and abort signals per client", async () => {
  const requests: Request[] = [];
  const fetchRequest: typeof fetch = async (input) => {
    assert.ok(input instanceof Request);
    requests.push(input);
    return Response.json(true);
  };
  const first = createOrbisClient({
    baseUrl: "https://first.example/orbis",
    headers: () => ({ Authorization: "Bearer first" }),
  });
  const second = createOrbisClient({
    baseUrl: "https://second.example",
    headers: () => ({ Authorization: "Bearer second" }),
  });
  first.client.setConfig({ fetch: fetchRequest });
  second.client.setConfig({ fetch: fetchRequest });

  const controller = new AbortController();
  await Promise.all([
    first.getSystemHasOrgEndpoint({
      signal: controller.signal,
      throwOnError: true,
    }),
    second.getSystemHasOrgEndpoint({ throwOnError: true }),
  ]);

  assert.deepEqual(
    requests
      .map((request) => [
        new URL(request.url).origin,
        new URL(request.url).pathname,
        request.headers.get("Authorization"),
      ])
      .sort(),
    [
      [
        "https://first.example",
        "/orbis/api/v1/system/has-organization",
        "Bearer first",
      ],
      [
        "https://second.example",
        "/api/v1/system/has-organization",
        "Bearer second",
      ],
    ],
  );
  controller.abort();
  const firstRequest = requests.find((request) =>
    request.url.startsWith("https://first.example/"),
  );
  assert.equal(firstRequest?.signal.aborted, true);
});

it("does not send an in-flight request after its endpoint changes", async () => {
  const started = Promise.withResolvers<void>();
  const resume = Promise.withResolvers<Record<string, string>>();
  const api = createOrbisClient({
    baseUrl: "https://original.example",
    headers: () => {
      started.resolve();
      return resume.promise;
    },
  });
  let sent = false;
  api.client.setConfig({
    fetch: async () => {
      sent = true;
      return Response.json(true);
    },
  });
  const request = api.getSystemHasOrgEndpoint({ throwOnError: true });
  await started.promise;
  api.client.setConfig({ baseUrl: "https://new.example" });
  resume.resolve({ Authorization: "Bearer new" });
  await assert.rejects(request, /endpoint changed/);
  assert.equal(sent, false);
});

it("runs single-flight refresh on 401 and replays POST requests with body intact", async () => {
  let currentToken = "expired-token";
  let refreshCount = 0;
  const recordedPayloads: string[] = [];

  const api = createOrbisClient({
    baseUrl: "https://school.example",
    headers: () => ({ Authorization: `Bearer ${currentToken}` }),
    fetch: async (input) => {
      const req = input instanceof Request ? input : new Request(input);
      const auth = req.headers.get("Authorization");
      if (req.method === "POST") {
        recordedPayloads.push(await req.clone().text());
      }
      if (auth === "Bearer expired-token") {
        return Response.json(
          { code: "ACCESS_TOKEN_EXPIRED", message: "expired" },
          { status: 401 },
        );
      }
      return Response.json({ data: { ok: true } }, { status: 200 });
    },
    refreshAccessToken: async () => {
      refreshCount += 1;
      await new Promise((r) => setTimeout(r, 10));
      currentToken = "fresh-token";
      return currentToken;
    },
  });

  const [r1, r2] = await Promise.all([
    api.getSession({ throwOnError: true }),
    api.batchRecordGrades({
      body: {
        items: [
          {
            student_id: "s1",
            period_id: "p1",
            section_subject_id: "ss1",
            score: "18",
            max_score: "20",
          },
        ],
      } as any,
      throwOnError: true,
    }),
  ]);

  assert.equal(refreshCount, 1);
  assert.ok(r1);
  assert.ok(r2);
  assert.equal(recordedPayloads.length, 2);
  assert.equal(recordedPayloads[0], recordedPayloads[1]);
});

it("skips 401 token refresh for public SSO endpoints but refreshes protected identity endpoints", async () => {
  let refreshCount = 0;
  let token = "expired";

  const api = createOrbisClient({
    baseUrl: "https://school.example",
    headers: () => ({ Authorization: `Bearer ${token}` }),
    fetch: async (input) => {
      const req = input instanceof Request ? input : new Request(input);
      if (token === "fresh" && req.url.endsWith("/identities/my")) {
        return Response.json({ data: [] }, { status: 200 });
      }
      return Response.json(
        { code: "UNAUTHORIZED", message: "unauthorized" },
        { status: 401 },
      );
    },
    refreshAccessToken: async () => {
      refreshCount += 1;
      token = "fresh";
      return token;
    },
  });

  await api.listPublicIdentityProviders().catch(() => {});
  await api
    .authorizeIdentityProvider({
      path: { provider: "oidc" },
      body: {
        redirect_uri: "https://school.example/login/oidc",
        state: "s1",
      } as any,
    })
    .catch(() => {});
  assert.equal(refreshCount, 0);

  const myRes = await api.listMyIdentities({ throwOnError: true });
  assert.ok(myRes);
  assert.equal(refreshCount, 1);
});
