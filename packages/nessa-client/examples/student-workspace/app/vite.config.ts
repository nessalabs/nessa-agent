import { realpathSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { defineConfig } from "vite"
import react from "@vitejs/plugin-react"
import tailwindcss from "@tailwindcss/vite"

import { sharedPackages, viteAliases } from "../../../../../scripts/nessa-ui-paths.mjs"

const here = dirname(fileURLToPath(import.meta.url))
const repo = resolve(here, "../../../../..")
const nessaUi = resolve(
  realpathSync(resolve(repo, "node_modules/@nessa-ui/react")),
  "src",
)

export default defineConfig({
  root: here,
  base: "./",
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: viteAliases(nessaUi),
    dedupe: [...sharedPackages],
  },
  server: { fs: { allow: [repo, dirname(nessaUi)] } },
  build: {
    outDir: resolve(here, "dist"),
    emptyOutDir: true,
    assetsInlineLimit: 100_000_000,
    cssCodeSplit: false,
    modulePreload: false,
    rollupOptions: {
      output: { format: "iife", inlineDynamicImports: true },
    },
  },
})
