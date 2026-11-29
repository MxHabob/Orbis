#!/usr/bin/env node
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptsDir = path.dirname(fileURLToPath(import.meta.url));

function validateR2Env() {
  const accountId = process.env.CLOUDFLARE_R2_ACCOUNT_ID;
  const bucket = process.env.CLOUDFLARE_R2_BUCKET;
  if (!/^[a-f0-9]{32}$/i.test(accountId ?? "")) {
    throw new Error(
      "CLOUDFLARE_R2_ACCOUNT_ID must be the 32-character Cloudflare account ID.",
    );
  }
  if (!/^[a-z0-9][a-z0-9-]{1,61}[a-z0-9]$/.test(bucket ?? "")) {
    throw new Error("CLOUDFLARE_R2_BUCKET must be a valid R2 bucket name.");
  }
  if (
    !process.env.CLOUDFLARE_R2_ACCESS_KEY_ID ||
    !process.env.CLOUDFLARE_R2_SECRET_ACCESS_KEY
  ) {
    throw new Error(
      "CLOUDFLARE_R2_ACCESS_KEY_ID and CLOUDFLARE_R2_SECRET_ACCESS_KEY are required.",
    );
  }
  return {
    accountId,
    bucket,
    endpointUrl: `https://${accountId}.r2.cloudflarestorage.com`,
  };
}

function runAws(args, dryRun) {
  if (dryRun) {
    console.log(`[dry-run] aws ${args.join(" ")}`);
    return;
  }
  const result = spawnSync("aws", args, { stdio: "inherit" });
  if (result.error) {
    throw new Error(`Could not start AWS CLI: ${result.error.message}`);
  }
  if (result.status !== 0) {
    throw new Error(`AWS CLI failed with exit code ${result.status}.`);
  }
}

function main() {
  const dryRun = process.argv.includes("--dry-run");
  const { bucket, endpointUrl } = dryRun
    ? {
        bucket: process.env.CLOUDFLARE_R2_BUCKET || "mulverse-desktop-updates",
        endpointUrl: `https://${process.env.CLOUDFLARE_R2_ACCOUNT_ID || "0".repeat(32)}.r2.cloudflarestorage.com`,
      }
    : validateR2Env();

  const corsPath = path.join(scriptsDir, "r2-cors-policy.json");
  const lifecyclePath = path.join(scriptsDir, "r2-lifecycle-policy.json");
  JSON.parse(fs.readFileSync(corsPath, "utf8"));
  JSON.parse(fs.readFileSync(lifecyclePath, "utf8"));

  runAws(
    [
      "s3api",
      "put-bucket-cors",
      "--bucket",
      bucket,
      "--cors-configuration",
      JSON.stringify({
        CORSRules: JSON.parse(fs.readFileSync(corsPath, "utf8")),
      }),
      "--endpoint-url",
      endpointUrl,
      "--region",
      "auto",
    ],
    dryRun,
  );

  runAws(
    [
      "s3api",
      "put-bucket-lifecycle-configuration",
      "--bucket",
      bucket,
      "--lifecycle-configuration",
      `file://${lifecyclePath}`,
      "--endpoint-url",
      endpointUrl,
      "--region",
      "auto",
    ],
    dryRun,
  );

  console.log(
    `${dryRun ? "[dry-run] Validated" : "Applied"} R2 CORS and lifecycle policies for bucket '${bucket}'.`,
  );
}

main();
