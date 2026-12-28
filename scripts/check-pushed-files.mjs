#!/usr/bin/env node
import { spawnSync } from "node:child_process"
import { fileURLToPath, pathToFileURL } from "node:url"

import { changedPaths, gitBase, gitOutput } from "./diff-plan-support.mjs"

export function pushedFileProblems({ ignored, diffCheck }) {
  const problems = ignored
    .filter(Boolean)
    .map((path) => `${path}: .gitignore says this is never committed`)
  for (const line of diffCheck.split("\n")) {
    if (/leftover conflict marker/.test(line)) problems.push(line.trim())
  }
  return problems
}

function git(args) {
  const result = spawnSync("git", args, { encoding: "utf8" })
  if (result.error) throw result.error
  return result
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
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
  const problems = pushedFileProblems({ ignored: ignored.split("\0"), diffCheck })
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
