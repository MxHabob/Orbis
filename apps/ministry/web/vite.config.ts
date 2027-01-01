import adapter from "@sveltejs/adapter-static";
import { sveltekit } from "@sveltejs/kit/vite";
import tailwindcss from "@tailwindcss/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [
    tailwindcss(),
    {
      name: "orbis-webkit-route-loading",
      enforce: "pre",
      transform(code, id) {
        const nodesStart = "export const nodes = [";
        const cleanId = id.split("?")[0].replace(/\\/g, "/");
        if (
          !/\/\.svelte-kit\/generated\/(?:(?:dev|build)\/)?client(?:-optimized)?\/app\.js$/.test(
            cleanId,
          ) ||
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
  server: {
    port: 4180,
    strictPort: true,
  },
  build: {
    target: "esnext",
    minify: true,
    sourcemap: false,
  },
});
