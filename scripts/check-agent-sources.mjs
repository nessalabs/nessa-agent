#!/usr/bin/env node
import { readFileSync, readdirSync, statSync } from "node:fs"
import { join, relative, sep } from "node:path"
import { fileURLToPath } from "node:url"
import { isGeneratedContract } from "./product-protocol/outputs.mjs"

const ROOT = fileURLToPath(new URL("..", import.meta.url))
const DESCRIPTORS = "crates/nessa-types/src/agents/vendors"
const ALLOWED = "scripts/agent-sources-allowed.json"
const SHARED_ROOTS = ["crates", "src", "src-tauri/src", "packages"]
const EXTENSIONS = [".rs", ".ts", ".tsx", ".js", ".mjs"]
const SKIPPED_FOLDERS = new Set([
  "node_modules",
  "target",
  "dist",
  "tests",
  "contract_tests",
  "stand_ins",
  "examples",
  "fixtures",
  "fixture",
  "generated",
  "in-memory",
])
const TEST_FILES =
  /(^|\/)(tests\.rs|generated\.(rs|ts)|testing\.ts|preview\.tsx|[^/]+\.states\.tsx|[^/]+\.test\.(ts|tsx|mjs|js))$/
const MODEL_PROVIDERS = new Set(["anthropic", "openai"])
const PROVIDER_NAMESPACES = new Set(["aws"])
const OWN_NAMES = /\bnessa[-_]agent[-_]engine\b/g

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
  const found = readdirSync(folder)
    .filter((file) => file.endsWith(".rs") && file !== "mod.rs")
    .map((file) => {
      const source = readFileSync(join(folder, file), "utf8")
      const name = /\bname:\s*(?:named\()?"([^"]+)"/.exec(source)?.[1]
      const values = [...source.matchAll(/"([^"\\]+)"/g)].map((match) => match[1])
      return { name, values }
    })
    .filter((descriptor) => descriptor.name)
  if (found.length === 0) throw new Error(`no descriptor found under ${DESCRIPTORS}`)
  return found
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
      if (run.length === 1 && /^v?\d+$/.test(run[0])) continue
      if (MODEL_PROVIDERS.has(run.join(""))) continue
      if (PROVIDER_NAMESPACES.has(run[0])) continue
      runs.push({ agent: descriptor.name, run, value })
    }
  }
  const seen = new Set()
  return runs.filter((entry) => {
    const key = `${entry.agent} ${entry.run.join(" ")}`
    if (seen.has(key)) return false
    seen.add(key)
    return true
  })
}

const blank = (text) => text.replace(/[^\n]/g, " ")

function blankTestItems(source) {
  let text = source
  let from = 0
  for (;;) {
    const start = text.indexOf("#[cfg(test)]", from)
    if (start === -1) return text
    const brace = text.indexOf("{", start)
    const semicolon = text.indexOf(";", start)
    let end
    if (brace === -1 || (semicolon !== -1 && semicolon < brace)) {
      end = semicolon === -1 ? text.length : semicolon + 1
    } else {
      let depth = 0
      end = text.length
      for (let index = brace; index < text.length; index += 1) {
        if (text[index] === "{") depth += 1
        else if (text[index] === "}") {
          depth -= 1
          if (depth === 0) {
            end = index + 1
            break
          }
        }
      }
    }
    text = text.slice(0, start) + blank(text.slice(start, end)) + text.slice(end)
    from = end
  }
}

export function stripRust(source) {
  const uncommented = source
    .replace(/\/\*[\s\S]*?\*\//g, blank)
    .replace(/\/\/[^\n]*/g, (comment) => blank(comment))
  return blankTestItems(uncommented)
}

export function stripScript(source) {
  return source
    .replace(/\/\*[\s\S]*?\*\//g, blank)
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
    const lineTokens = tokens(line.replace(OWN_NAMES, " "))
    const agents = new Set()
    for (const { agent, run, value } of runs) {
      if (agents.has(agent) || !contains(lineTokens, run)) continue
      agents.add(agent)
      found.push({ path, line: index + 1, agent, value })
    }
  })
  return found
}

function shared(path) {
  const parts = path.split(sep)
  if (parts.some((part) => SKIPPED_FOLDERS.has(part) || part === "vendors")) return false
  const name = path.split(sep).join("/")
  if (TEST_FILES.test(name) || isGeneratedContract(name)) return false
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

export function allowed(root = ROOT) {
  try {
    return JSON.parse(readFileSync(join(root, ALLOWED), "utf8"))
  } catch {
    return []
  }
}

export function check(root = ROOT, roots = SHARED_ROOTS) {
  const runs = forbiddenRuns(descriptors(root))
  const allowances = allowed(root)
  const files = roots.flatMap((folder) => walk(root, folder, []))
  return files.flatMap((path) => {
    const source = readFileSync(join(root, path), "utf8")
    const lines = source.split("\n")
    return findings(relative(root, join(root, path)), source, runs).filter(
      (finding) =>
        !allowances.some(
          (allowance) =>
            allowance.path === finding.path &&
            lines[finding.line - 1].includes(allowance.line),
        ),
    )
  })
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
