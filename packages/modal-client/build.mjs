import { readFileSync, writeFileSync } from "node:fs"
import process from "node:process"
import { fileURLToPath, URL } from "node:url"

import { build } from "esbuild"

const at = (name) => fileURLToPath(new URL(name, import.meta.url))
const helper = at("../../crates/nessa-compute/src/infrastructure/modal/helper.mjs")

const built = await build({
  entryPoints: [at("src/main.ts")],
  bundle: true,
  platform: "node",
  target: "node22",
  format: "esm",
  minify: true,
  legalComments: "eof",
  write: false,
  banner: {
    js: 'import { createRequire as nessaRequire } from "node:module"; const require = nessaRequire(import.meta.url);',
  },
})
const text = built.outputFiles[0].text

if (process.argv.includes("--check")) {
  if (readFileSync(helper, "utf8") !== text) {
    process.stderr.write(
      "helper.mjs is out of date: run pnpm --dir packages/modal-client build\n",
    )
    process.exit(1)
  }
} else {
  writeFileSync(helper, text)
}
