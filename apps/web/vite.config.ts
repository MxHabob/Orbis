import fs from "node:fs";
import path from "node:path";
import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

const repoRoot = path.resolve(import.meta.dirname, "../..");
const realRepoRoot = fs.existsSync(repoRoot)
  ? fs.realpathSync(repoRoot)
  : repoRoot;

const tauriDevHost = process.env.TAURI_DEV_HOST;
const remoteDevHost =
  tauriDevHost && tauriDevHost !== "127.0.0.1" && tauriDevHost !== "localhost"
    ? tauriDevHost
    : undefined;

export default defineConfig(() => {
  return {
    plugins: [
      tailwindcss(),
      {
        name: "orbis-webkit-route-loading",
        enforce: "pre",
        transform(code, id) {
          const nodesStart = "export const nodes = [";
          const cleanId = id.split("?")[0].replace(/\\/g, "/");
          if (
            (!cleanId.endsWith("/.svelte-kit/generated/dev/client/app.js") &&
              !cleanId.endsWith("/.svelte-kit/generated/client/app.js") &&
              !cleanId.endsWith(
                "/.svelte-kit/generated/client-optimized/app.js",
              )) ||
            !code.includes(nodesStart)
          )
            return;

          // Older JavaScriptCore can expose uninitialized exports when route
          // imports evaluate concurrently. See WebKit/WebKit#57827.
          return code
            .replace(
              nodesStart,
              `let routeImportQueue = Promise.resolve();
const loadRouteNode = (load) => {
  let pending;
  return () => {
    if (!/AppleWebKit/.test(navigator.userAgent) || /(?:Chrome|Chromium)\\//.test(navigator.userAgent)) {
      return load();
    }
    if (!pending) {
      pending = routeImportQueue.then(load).catch((error) => {
        pending = undefined;
        throw error;
      });
      routeImportQueue = pending.then(() => {}, () => {});
    }
    return pending;
  };
};
export const nodes = [`,
            )
            .replace(
              /\(\) => import\((['"]\.\/nodes\/\d+['"])\)/g,
              "loadRouteNode(() => import($1))",
            );
        },
      },
      sveltekit({
        compilerOptions: {
          runes: ({ filename }) =>
            filename.split(/[/\\]/).includes("node_modules") ? undefined : true,
        },
        adapter: adapter({
          fallback: "index.html",
        }),
      }),
    ],
    optimizeDeps: {
      // Prebundle the native menu dependencies before the first WebView load.
      // Late discovery forces a dev-server reload while route imports are pending.
      include: ["@tauri-apps/api/dpi", "@tauri-apps/api/menu"],
    },
    // ── Build Optimization ─────────────────────────────────────────────
    build: {
      target: "esnext",
      minify: true,
      sourcemap: false,
      manifest: true,
      rolldownOptions: {
        output: {
          codeSplitting: {
            groups: [
              {
                name: "vendor-icons",
                test: (id: string) =>
                  id.includes("node_modules") && id.includes("@orbis/icons"),
                priority: 10,
              },
              {
                name: "vendor-tauri",
                test: (id: string) =>
                  id.includes("node_modules") && id.includes("@tauri-apps"),
                priority: 10,
              },
              {
                name: "vendor-query",
                test: (id: string) =>
                  id.includes("node_modules") && id.includes("@tanstack"),
                priority: 10,
              },
              {
                name: "vendor-utils",
                test: (id: string) =>
                  id.includes("node_modules") && id.includes("zod"),
                priority: 10,
              },
              {
                name: "settings",
                test: (id: string) =>
                  /[\\/]features[\\/]settings[\\/]/.test(id),
                entriesAware: true,
                maxSize: 300 * 1024,
              },
            ],
          },
        },
      },
      // XLSX is lazy-loaded and compresses to ~142 kB; route chunks remain below 350 kB.
      chunkSizeWarningLimit: 450,
    },
    // Tauri expects a fixed port; fail if that port is not available
    server: {
      port: 4173,
      strictPort: true,
      shortcuts: false,
      host: tauriDevHost || "127.0.0.1",
      headers: {
        "Cache-Control": "no-store",
      },
      fs: {
        allow: Array.from(new Set([repoRoot, realRepoRoot])),
      },
      // Local HMR shares the Vite server port.
      hmr: remoteDevHost
        ? {
            protocol: "ws",
            host: remoteDevHost,
            port: 4174,
          }
        : undefined,
      watch: {
        ignored: ["**/src/lib/paraglide/**", "**/build/**"],
      },
    },
  };
});
