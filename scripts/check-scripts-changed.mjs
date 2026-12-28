#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { existsSync } from "node:fs"
import { pathToFileURL } from "node:url"

import { changedPaths, gitBase, gitOutput } from "./diff-plan-support.mjs"

const NODE_TEST = /\.test\.(mjs|js|cjs)$/
const SCRIPT = /\.(mjs|js|cjs)$/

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
