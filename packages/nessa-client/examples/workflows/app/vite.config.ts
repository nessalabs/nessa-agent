import { dirname } from "node:path"
import { fileURLToPath } from "node:url"

import { defineConfig } from "vite"

export default defineConfig({
  root: dirname(fileURLToPath(import.meta.url)),
  base: "./",
  build: {
    assetsInlineLimit: 100_000_000,
    cssCodeSplit: false,
    modulePreload: false,
    rollupOptions: {
      output: { format: "iife", inlineDynamicImports: true },
    },
  },
})
