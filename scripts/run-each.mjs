#!/usr/bin/env node
import { pathToFileURL } from "node:url"

import { runScripts } from "./diff-plan-support.mjs"

export function runEach(scripts, run) {
  return scripts.filter((script) => run(script) !== 0)
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const scripts = process.argv.slice(2)
  if (scripts.length === 0) {
    process.stderr.write("usage: run-each.mjs <package script>...\n")
    process.exit(2)
  }
  const failed = runEach(scripts, (script) => runScripts([script]))
  if (failed.length > 0) {
    process.stderr.write(`failed: ${failed.join(", ")}\n`)
    process.exitCode = 1
  }
}
