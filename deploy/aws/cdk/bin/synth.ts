import { readFileSync, writeFileSync } from "node:fs"
import { synthesize, TEMPLATE_PATH } from "../lib/template.ts"

const { body, bodyBytes } = synthesize()
if (process.argv.includes("--check")) {
  let committed = ""
  try {
    committed = readFileSync(TEMPLATE_PATH, "utf8")
  } catch {}
  if (committed !== body) {
    console.error(
      "template/nessa.template.json is stale. Run `pnpm synth` and commit the result.",
    )
    process.exit(1)
  }
  console.log(`template is current (${bodyBytes} bytes)`)
} else {
  writeFileSync(TEMPLATE_PATH, body)
  console.log(`wrote template/nessa.template.json (${bodyBytes} bytes)`)
}
