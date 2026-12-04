#!/usr/bin/env node
/**
 * Run the `node --test` files a branch changes, and the test beside each
 * script it changes (`name.mjs` is tested by `name.test.mjs`).
 *
 * A suite that reaches a script from further away, such as the whole
 * `pnpm scripts:test`, is CI's.
 */
import { spawnSync } from "node:child_process"
import { existsSync } from "node:fs"
import { pathToFileURL } from "node:url"

import { changedPaths, gitBase, gitOutput } from "./check-changed.mjs"

const NODE_TEST = /\.test\.(mjs|js|cjs)$/
const SCRIPT = /\.(mjs|js|cjs)$/

/** The node test files for these paths that exist, sorted. */
export function scriptTests(paths, exists) {
  const tests = new Set()
  for (const path of paths) {
    if (!path.startsWith("scripts/") && !path.startsWith("verification/")) continue
    if (NODE_TEST.test(path)) {
      if (exists(path)) tests.add(path)
      continue
    }
    if (!SCRIPT.test(path)) continue
    const beside = path.replace(SCRIPT, ".test.$1")
    if (exists(beside)) tests.add(beside)
  }
  return [...tests].sort()
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const tests = scriptTests(changedPaths(gitOutput, gitBase(gitOutput)), existsSync)
  if (tests.length > 0) {
    const result = spawnSync(process.execPath, ["--test", ...tests], { stdio: "inherit" })
    if (result.error) throw result.error
    process.exitCode = result.status ?? 1
  }
}
