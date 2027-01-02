import { readFileSync, realpathSync } from "node:fs"
import { basename, dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { defineConfig, searchForWorkspaceRoot } from "vite"
import react from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"
import { lightbox } from "@nessalabs/lightbox/vite"

import { sharedPackages, viteAliases } from "./scripts/nessa-ui-paths.mjs"
import { limitGroupSelectors } from "./src/desktop/limit-group-selectors"
import { lateStyles } from "./src/desktop/lazy/late-styles"
import { preloadedWithLazyChunk } from "./src/desktop/lazy/preload-dependencies"
import { appSandbox } from "./src/desktop/widgets/app/sandbox/serve"
import { pageClient } from "./src/desktop/widgets/app/sandbox/page-client"
import { embedLoadFallback } from "./src/host/load-fallback.mjs"
import { gatewayOrigin, parseStage } from "./src/env/gateway-ports"
import { loadEnvironment } from "./src/env/environment"

const nessaUiPkg = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "node_modules/@nessa-ui/react",
)
let nessaUi
try {
  nessaUi = resolve(realpathSync(nessaUiPkg), "src")
} catch {
  throw new Error(
    `Cannot resolve @nessa-ui/react at ${nessaUiPkg}. Run pnpm install — it clones nessalabs/nessa_ui into .vendor.`,
  )
}

const host = process.env.TAURI_DEV_HOST
const stage = parseStage(process.env.NESSA_STAGE)
const override = (process.env.NESSA_PORT ?? "").trim()
const gatewayTarget =
  process.env.NESSA_BROWSER_GATEWAY_URL ??
  (override === "" ? gatewayOrigin(stage) : `http://127.0.0.1:${Number(override)}`)
const tlsCert = process.env.NESSA_BROWSER_TLS_CERT
const tlsKey = process.env.NESSA_BROWSER_TLS_KEY
if (Boolean(tlsCert) !== Boolean(tlsKey))
  throw new Error("Set both browser TLS certificate and key")

let bundledStage: string | undefined

export default defineConfig({
  plugins: [
    {
      name: "nessa-load-fallback",
      transformIndexHtml: {
        order: "pre",
        handler(html, ctx) {
          const filename = ctx.filename ?? ""
          const name = basename(filename)
          if (name !== "index.html" && name !== "desktop.html") return html
          if (filename.includes("/verification/")) return html
          return embedLoadFallback(html)
        },
      },
    },
    react(),
    tailwindcss(),
    lateStyles(),
    lightbox({ setup: "/src/desktop/lightbox.setup.tsx" }),
    {
      name: "limit-group-selectors",
      transform(code, id) {
        if (!id.includes(".css")) return
        if (!code.includes(":is(:where(")) return
        const next = limitGroupSelectors(code)
        if (next === code) return
        return { code: next, map: null }
      },
    },
    appSandbox(
      readFileSync(
        resolve(
          dirname(fileURLToPath(import.meta.url)),
          "src/desktop/widgets/app/sandbox/proxy.html",
        ),
      ),
    ),
    pageClient(
      resolve(
        dirname(fileURLToPath(import.meta.url)),
        "packages/nessa-client/src/entrances/page.ts",
      ),
    ),
    {
      name: "nessa-bundle-stage",
      apply: "build",
      configResolved(config) {
        bundledStage = loadEnvironment(config.env, config.env.DEV).stage
      },
      generateBundle() {
        if (bundledStage === undefined)
          throw new Error("Vite did not resolve a bundle stage")
        this.emitFile({
          type: "asset",
          fileName: "nessa-stage.json",
          source: `${JSON.stringify({ stage: bundledStage })}\n`,
        })
      },
    },
  ],
  clearScreen: false,
  server: {
    https:
      tlsCert && tlsKey
        ? { cert: readFileSync(tlsCert), key: readFileSync(tlsKey) }
        : undefined,
    proxy: {
      "/browser": {
        target: gatewayTarget,
        ws: true,
      },
      "^/connection(\\?.*)?$": {
        target: gatewayTarget,
        ws: true,
      },
      "^/live$": {
        target: gatewayTarget,
        ws: true,
      },
      "/onboarding": {
        target: gatewayTarget,
      },
      "/attachments": {
        target: gatewayTarget,
      },
      "/mcp-resources": {
        target: gatewayTarget,
      },
    },
    port: 1420,
    strictPort: true,
    host: host ?? "127.0.0.1",
    headers: {
      "Cache-Control": "no-store",
    },
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: {
      ignored: [
        "**/src-tauri/**",
        `${resolve(dirname(fileURLToPath(import.meta.url)), "target")}/**`,
        "**/.vendor/nessa_ui/apps/**",
        "**/.vendor/nessa_ui/validation/**",
        `${resolve(dirname(fileURLToPath(import.meta.url)), ".claude/worktrees")}/**`,
      ],
    },
    fs: { allow: [searchForWorkspaceRoot(process.cwd()), dirname(nessaUi)] },
  },
  resolve: {
    alias: viteAliases(nessaUi),
    dedupe: [...sharedPackages, "yjs"],
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  worker: { format: "es" },
  optimizeDeps: {
    include: [
      "@nessa-ui/react > @pierre/diffs/worker",
      "@nessa-ui/react > @pierre/diffs/worker/worker.js",
    ],
  },
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari15",
    minify: process.env.TAURI_ENV_DEBUG ? false : "esbuild",
    sourcemap: Boolean(process.env.TAURI_ENV_DEBUG),
    modulePreload: { resolveDependencies: preloadedWithLazyChunk },
    rollupOptions: {
      input: {
        panel: resolve("index.html"),
        desktop: resolve("desktop.html"),
        call: resolve("call.html"),
        ask: resolve("ask.html"),
        card: resolve("card.html"),
        grant: resolve("grant.html"),
        output: resolve("output.html"),
      },
      treeshake: {
        moduleSideEffects: (id: string) => !id.startsWith(nessaUi) || id.endsWith(".css"),
      },
      output: {
        manualChunks(id) {
          if (
            /\/lucide-react\/dist\/esm\/icons\/(?:chevron-left|plus|loader-circle|folder|git-merge|paperclip|trash-2)\.js$/.test(
              id,
            ) ||
            id.endsWith("/src/conversation/model/pull-checks.ts") ||
            id.endsWith("/components/empty-state.tsx") ||
            id.endsWith("/components/kbd.tsx") ||
            id.endsWith("/components/loading-text.tsx")
          )
            return "shared-ui"
        },
      },
    },
  },
})
