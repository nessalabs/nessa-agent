#!/usr/bin/env node
import { appendFileSync, readFileSync } from "node:fs"
import { relative } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { FILES_API_LIMIT, readWorkspace } from "./ci-plan.mjs"

export const RUNNER = "nessa-sandbox-runner"

export const FIXED_INPUTS = [
  ".github/workflows/sandbox-image.yml",
  "Cargo.lock",
  "Cargo.toml",
  "rust-toolchain.toml",
  "deploy/sandbox-image/",
  "crates/nessa-sdk/harnesses/claude-acp/package.json",
  "crates/nessa-sdk/harnesses/claude-acp/package-lock.json",
  "crates/nessa-sdk/harnesses/codex-acp/package.json",
  "crates/nessa-sdk/harnesses/codex-acp/package-lock.json",
  "scripts/sandbox-runner-inputs.mjs",
  "scripts/ci-plan.mjs",
  "scripts/documentation-only.mjs",
]

function normalise(path) {
  const parts = []
  for (const part of path.split("/")) {
    if (part === "" || part === ".") continue
    if (part === "..") parts.pop()
    else parts.push(part)
  }
  return parts.join("/")
}

export function runnerInputs(graph, root = RUNNER) {
  const byDir = new Map(graph.members.map((member) => [member.dir, member]))
  const start = graph.members.find((member) => member.name === root)
  if (!start) throw new Error(`the workspace has no member ${root}`)
  const seen = new Set()
  const queue = [start]
  while (queue.length > 0) {
    const member = queue.pop()
    if (seen.has(member.dir)) continue
    seen.add(member.dir)
    for (const path of member.paths) {
      const target = byDir.get(normalise(`${member.dir}/${path}`))
      if (target) queue.push(target)
    }
    for (const other of graph.members) {
      const folder = other.dir.split("/").at(-1)
      if (other !== member && member.text.includes(`../${folder}/src`)) queue.push(other)
    }
  }
  return [...[...seen].sort().map((dir) => `${dir}/`), ...FIXED_INPUTS]
}

export function touchesRunner(files, inputs) {
  if (files.length >= FILES_API_LIMIT) return true
  return files.some((file) =>
    [file.filename, file.previous_filename]
      .filter((name) => typeof name === "string")
      .some((name) =>
        inputs.some((input) =>
          input.endsWith("/") ? name.startsWith(input) : name === input,
        ),
      ),
  )
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const root =
    relative(process.cwd(), fileURLToPath(new URL("..", import.meta.url))) || "."
  const inputs = runnerInputs(readWorkspace(root))
  let run = true
  if (process.env.EVENT === "pull_request") {
    const files = readFileSync(0, "utf8")
      .split("\n")
      .filter((line) => line.trim() !== "")
      .map((line) => JSON.parse(line))
    run = touchesRunner(files, inputs)
  }
  process.stdout.write(`${JSON.stringify({ run, inputs }, null, 2)}\n`)
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `run=${run}\n`)
}
