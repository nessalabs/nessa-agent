#!/usr/bin/env node
import { appendFileSync, readFileSync, readdirSync } from "node:fs"
import { join, relative } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { FILES_API_LIMIT, readWorkspace } from "./ci-plan.mjs"

export const RUNNER = "nessa-sandbox-runner"

export const FIXED_INPUTS = [
  ".github/workflows/sandbox-image.yml",
  "Cargo.lock",
  "Cargo.toml",
  "rust-toolchain.toml",
  "deploy/sandbox-image/",
  "crates/nessa-sandbox/",
  "crates/nessa-sdk/harnesses/claude-acp/package.json",
  "crates/nessa-sdk/harnesses/claude-acp/package-lock.json",
  "crates/nessa-sdk/harnesses/codex-acp/package.json",
  "crates/nessa-sdk/harnesses/codex-acp/package-lock.json",
  "scripts/sandbox-runner-inputs.mjs",
  "scripts/ci-plan.mjs",
  "scripts/documentation-only.mjs",
  "scripts/rust-packages.mjs",
  "scripts/sdk-crates.mjs",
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

const INCLUDED =
  /(?:include(?:_str|_bytes)?!\(\s*(?:concat!\(\s*env!\(\s*"CARGO_MANIFEST_DIR"\s*\)\s*,\s*)?|#\[path\s*=\s*)"([^"]+)"/g

export function includedPaths(file, source, crateDir) {
  const directory = file.split("/").slice(0, -1).join("/")
  return [...source.matchAll(INCLUDED)].map((match) =>
    match[0].includes("CARGO_MANIFEST_DIR")
      ? normalise(`${crateDir}/${match[1]}`)
      : normalise(`${directory}/${match[1]}`),
  )
}

export function rustSources(root, dir) {
  const found = []
  const walk = (at) => {
    let entries
    try {
      entries = readdirSync(join(root, at), { withFileTypes: true })
    } catch {
      return
    }
    for (const entry of entries) {
      const path = `${at}/${entry.name}`
      if (entry.isDirectory()) walk(path)
      else if (entry.name.endsWith(".rs"))
        found.push({ file: path, source: readFileSync(join(root, path), "utf8") })
    }
  }
  walk(dir)
  return found
}

export function runnerInputs(graph, root = RUNNER, sources = () => []) {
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
  const dirs = [...seen].sort().map((dir) => `${dir}/`)
  const included = [
    ...new Set(
      [...seen].flatMap((dir) =>
        sources(dir).flatMap(({ file, source }) => includedPaths(file, source, dir)),
      ),
    ),
  ]
    .filter((path) => !dirs.some((dir) => path.startsWith(dir)))
    .sort()
  return [...dirs, ...included, ...FIXED_INPUTS]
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
  const inputs = runnerInputs(readWorkspace(root), RUNNER, (dir) =>
    rustSources(root, dir),
  )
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
