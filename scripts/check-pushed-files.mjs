#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { fileURLToPath, pathToFileURL } from "node:url"

import { changedPaths, gitBase, gitOutput } from "./diff-plan-support.mjs"
import {
  OUTPUT_PATH as GATES_OUTPUT_PATH,
  SOURCE_PATH as GATES_SOURCE_PATH,
  gatesFreshnessFailures,
} from "./generate-gates.mjs"

export function gatesCheckFailures(paths, repoRoot) {
  const touchesGates = paths.some(
    (path) => path === GATES_SOURCE_PATH || path === GATES_OUTPUT_PATH,
  )
  return touchesGates ? gatesFreshnessFailures(repoRoot) : []
}

export function pushedFileProblems({ ignored, diffCheck, gatesFailures = [] }) {
  const problems = ignored
    .filter(Boolean)
    .map((path) => `${path}: .gitignore says this is never committed`)
  for (const line of diffCheck.split("\n")) {
    if (/leftover conflict marker/.test(line)) problems.push(line.trim())
  }
  problems.push(...gatesFailures)
  return problems
}

function git(args) {
  const result = spawnSync("git", args, { encoding: "utf8" })
  if (result.error) throw result.error
  return result
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const root = fileURLToPath(new URL("..", import.meta.url))
  const base = gitBase(gitOutput)
  const paths = changedPaths(gitOutput, base)
  const ignored =
    paths.length === 0
      ? ""
      : git([
          "ls-files",
          "-z",
          "--cached",
          "--ignored",
          "--exclude-standard",
          "--",
          ...paths,
        ]).stdout
  const diffCheck = base ? git(["diff", "--check", base]).stdout : ""
  const problems = pushedFileProblems({
    ignored: ignored.split("\0"),
    diffCheck,
    gatesFailures: gatesCheckFailures(paths, root),
  })
  if (problems.length > 0) {
    process.stderr.write(`${problems.join("\n")}\n`)
    process.exitCode = 1
  } else if (base) {
    const comments = spawnSync(
      process.execPath,
      [
        fileURLToPath(new URL("./source-comments.mjs", import.meta.url)),
        "check",
        "--base",
        base,
      ],
      { stdio: "inherit" },
    )
    if (comments.error) throw comments.error
    process.exitCode = comments.status ?? 1
  }
}
