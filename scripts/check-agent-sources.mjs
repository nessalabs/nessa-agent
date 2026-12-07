#!/usr/bin/env node
import { readFileSync, readdirSync, statSync } from "node:fs"
import { join, relative, sep } from "node:path"
import { fileURLToPath } from "node:url"

const ROOT = fileURLToPath(new URL("..", import.meta.url))
const DESCRIPTORS = "crates/nessa-types/src/agents/vendors"
const SHARED_ROOTS = ["crates", "src", "src-tauri/src", "packages", "scripts"]
const EXTENSIONS = [".rs", ".ts", ".tsx", ".js", ".mjs"]
const SKIPPED_FOLDERS = new Set([
  "node_modules",
  "target",
  "dist",
  "tests",
  "examples",
  "fixtures",
  "generated",
])
const MODEL_PROVIDERS = new Set(["anthropic", "openai"])

export function tokens(text) {
  return text
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/([A-Z])([A-Z][a-z])/g, "$1 $2")
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean)
    .map((token) => token.toLowerCase())
}

export function descriptors(root = ROOT) {
  const folder = join(root, DESCRIPTORS)
  return readdirSync(folder)
    .filter((file) => file.endsWith(".rs") && file !== "mod.rs")
    .map((file) => {
      const source = readFileSync(join(folder, file), "utf8")
      const name = /\bname:\s*"([^"]+)"/.exec(source)?.[1]
      const values = [...source.matchAll(/"([^"\\]+)"/g)].map((match) => match[1])
      return { name, values }
    })
    .filter((descriptor) => descriptor.name)
}

export function forbiddenRuns(list) {
  const counts = new Map()
  for (const descriptor of list) {
    for (const value of new Set(descriptor.values)) {
      counts.set(value, (counts.get(value) ?? 0) + 1)
    }
  }
  const runs = []
  for (const descriptor of list) {
    runs.push({
      agent: descriptor.name,
      run: tokens(descriptor.name),
      value: descriptor.name,
    })
    for (const value of descriptor.values) {
      const run = tokens(value)
      if (counts.get(value) !== 1 || run.length === 0) continue
      if (run.length === 1 && MODEL_PROVIDERS.has(run[0])) continue
      runs.push({ agent: descriptor.name, run, value })
    }
  }
  return runs
}

export function stripRust(source) {
  const test = source.search(/#\[cfg\(test\)\]\s*(pub\s+)?mod\s+\w+\s*\{/)
  const kept = test === -1 ? source : source.slice(0, test)
  return kept.replace(/\/\*[\s\S]*?\*\//g, " ").replace(/\/\/[^\n]*/g, " ")
}

export function stripScript(source) {
  return source
    .replace(/\/\*[\s\S]*?\*\//g, " ")
    .replace(/(^|[^:"'`\\])\/\/[^\n]*/g, "$1 ")
}

function contains(haystack, run) {
  outer: for (let start = 0; start + run.length <= haystack.length; start += 1) {
    for (let index = 0; index < run.length; index += 1) {
      if (haystack[start + index] !== run[index]) continue outer
    }
    return true
  }
  return false
}

export function findings(path, source, runs) {
  const text = path.endsWith(".rs") ? stripRust(source) : stripScript(source)
  const found = []
  text.split("\n").forEach((line, index) => {
    const lineTokens = tokens(line)
    for (const { agent, run, value } of runs) {
      if (contains(lineTokens, run)) found.push({ path, line: index + 1, agent, value })
    }
  })
  return found
}

function shared(path) {
  const parts = path.split(sep)
  if (parts.some((part) => SKIPPED_FOLDERS.has(part) || part === "vendors")) return false
  if (/\.test\.(ts|tsx|mjs|js)$/.test(path)) return false
  return EXTENSIONS.some((extension) => path.endsWith(extension))
}

function walk(root, folder, files) {
  let entries
  try {
    entries = readdirSync(join(root, folder))
  } catch {
    return files
  }
  for (const entry of entries) {
    const path = join(folder, entry)
    const stat = statSync(join(root, path))
    if (stat.isDirectory()) {
      if (!SKIPPED_FOLDERS.has(entry) && !entry.startsWith(".")) walk(root, path, files)
    } else if (shared(path)) {
      files.push(path)
    }
  }
  return files
}

export function check(root = ROOT, roots = SHARED_ROOTS) {
  const runs = forbiddenRuns(descriptors(root))
  const files = roots.flatMap((folder) => walk(root, folder, []))
  return files.flatMap((path) =>
    findings(
      relative(root, join(root, path)),
      readFileSync(join(root, path), "utf8"),
      runs,
    ),
  )
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const strict = process.argv.includes("--strict")
  const found = check()
  const byFile = new Map()
  for (const finding of found)
    byFile.set(finding.path, (byFile.get(finding.path) ?? 0) + 1)
  if (process.argv.includes("--list")) {
    for (const finding of found)
      console.log(`${finding.path}:${finding.line} ${finding.agent} (${finding.value})`)
  }
  console.log(
    `agent source check: ${found.length} agent-specific values in ${byFile.size} shared files`,
  )
  if (strict && found.length > 0) process.exit(1)
}
