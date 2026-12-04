#!/usr/bin/env node
/**
 * Refuse a branch that commits what no one meant to commit: a file
 * `.gitignore` says is never tracked (the model checker's `states/` output,
 * `target/`, `node_modules/`), or a leftover merge conflict marker.
 *
 * `.gitignore` is the one list of what does not belong in the repository;
 * this asks git about it rather than keeping a second list. A file added with
 * `git add -f` on purpose is the exception to name in the refusal.
 */
import { spawnSync } from "node:child_process"
import { pathToFileURL } from "node:url"

import { changedPaths, gitBase, gitOutput } from "./check-changed.mjs"

/** Problems in what `git` says about the branch's paths, one sentence each. */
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
  }
}
