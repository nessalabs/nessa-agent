import { spawnSync } from "node:child_process"
import { lstatSync } from "node:fs"
import { createRequire } from "node:module"
import { dirname, resolve } from "node:path"
import { pathToFileURL } from "node:url"

import { changedPaths, gitOutput } from "./diff-plan-support.mjs"
import { filesystemTestsFor } from "./check-frontend-inputs.mjs"

const require = createRequire(import.meta.url)

function runTool(tool, args) {
  const manifest = require.resolve(`${tool}/package.json`)
  const { bin } = require(manifest)
  const executable = resolve(dirname(manifest), typeof bin === "string" ? bin : bin[tool])
  const result = spawnSync(process.execPath, [executable, ...args], { stdio: "inherit" })
  if (result.error) throw result.error
  return result.status ?? 1
}

function linted(path) {
  return /^(src|packages|verification)\//.test(path)
}

export function checkFrontend(
  paths,
  run = runTool,
  exists = (file) => lstatSync(file, { throwIfNoEntry: false })?.isFile(),
) {
  const existing = paths.filter(exists)
  const format = existing.filter(
    (path) =>
      linted(path) ||
      path.startsWith("scripts/") ||
      /^(package\.json|(eslint|prettier)\.config\.js)$/.test(path),
  )
  const lint = existing.filter(linted)
  const related = paths.filter(
    (path) =>
      /^(src|packages|verification\/conversation)\//.test(path) &&
      !path.startsWith("packages/github-webhooks/"),
  )
  const filesystem = filesystemTestsFor(paths)
  for (const [tool, options, files] of [
    ["prettier", ["--check", "--ignore-unknown", "--"], format],
    ["eslint", ["--no-warn-ignored", "--"], lint],
    ["vitest", ["run", "--config", "vitest.config.ts"], filesystem],
    [
      "vitest",
      ["related", "--run", "--config", "vitest.config.ts", "--passWithNoTests"],
      related,
    ],
  ]) {
    if (files.length === 0) continue
    const status = run(tool, [...options, ...files.map((file) => `./${file}`)])
    if (status !== 0) return status
  }
  return 0
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const paths = changedPaths(gitOutput)
  if (paths.length === 0) throw new Error("No changed paths for frontend:changed")
  process.exitCode = checkFrontend(paths)
}
