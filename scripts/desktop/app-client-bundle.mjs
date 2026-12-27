import { mkdirSync } from "node:fs"
import { basename, dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { build } from "vite"

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..")

export async function bundleAppClient(outFile) {
  mkdirSync(dirname(outFile), { recursive: true })
  await build({
    configFile: false,
    root,
    logLevel: "error",
    build: {
      lib: {
        entry: resolve(root, "packages/nessa-client/src/entrances/node.ts"),
        formats: ["es"],
        fileName: () => basename(outFile),
      },
      outDir: dirname(outFile),
      emptyOutDir: false,
      target: "es2022",
      rollupOptions: { external: /^node:/, output: { inlineDynamicImports: true } },
      minify: true,
      copyPublicDir: false,
      reportCompressedSize: false,
    },
  })
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const out = process.argv[2]
  if (!out) {
    console.error("usage: app-client-bundle.mjs <out-file>")
    process.exit(2)
  }
  await bundleAppClient(resolve(out))
}
