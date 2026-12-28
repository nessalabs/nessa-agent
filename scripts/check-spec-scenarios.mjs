#!/usr/bin/env node
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"

import { parseFeatureRules } from "./architecture/feature-rules.mjs"

const RUST_SCENARIO_FN =
  /\bfn\s+(?:spec|prop|proof)_([a-z][a-z0-9]*_[0-9]+_[a-z0-9_]+)\b/g
const TS_SCENARIO_TAG = /\[([A-Z][A-Z0-9]*-[0-9]+)\|[a-z]+\|([a-z0-9-]+)\]/g
const TS_TEST_FILE = /\.(test|spec)\.(ts|tsx|mjs|js)$/
const STORY_SCENARIO =
  /rule\s*:\s*["']([A-Z][A-Z0-9]*-[0-9]+)["'][^}]*?scenario\s*:\s*["']([a-z0-9-]+)["']|scenario\s*:\s*["']([a-z0-9-]+)["'][^}]*?rule\s*:\s*["']([A-Z][A-Z0-9]*-[0-9]+)["']/gs

function walkFiles(dir, predicate, out = []) {
  if (!existsSync(dir)) return out
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (
      entry.name === "node_modules" ||
      entry.name === "target" ||
      entry.name === ".git" ||
      entry.name === "dist"
    ) {
      continue
    }
    const full = join(dir, entry.name)
    if (entry.isDirectory()) {
      walkFiles(full, predicate, out)
    } else if (predicate(entry.name, full)) {
      out.push(full)
    }
  }
  return out
}

export function checkSpecScenarios(root, featureFiles) {
  const required = []
  for (const rel of featureFiles) {
    const abs = join(root, rel)
    if (!existsSync(abs)) continue
    const parsed = parseFeatureRules(readFileSync(abs, "utf8"))
    for (const rule of parsed.rules) {
      for (const slug of rule.requiredScenarios ?? []) {
        required.push({ file: rel, ruleId: rule.id, slug })
      }
    }
  }

  if (required.length === 0) {
    return { checked: 0, missing: [] }
  }

  const rustFns = new Set()
  for (const dir of ["crates", "src-tauri"]) {
    for (const abs of walkFiles(join(root, dir), (name) => name.endsWith(".rs"))) {
      const text = readFileSync(abs, "utf8")
      RUST_SCENARIO_FN.lastIndex = 0
      let match
      while ((match = RUST_SCENARIO_FN.exec(text)) !== null) {
        rustFns.add(match[1])
      }
    }
  }

  const tsTags = new Set()
  for (const dir of ["src", "packages", "verification", "scripts"]) {
    for (const abs of walkFiles(join(root, dir), (name) => TS_TEST_FILE.test(name))) {
      const text = readFileSync(abs, "utf8")
      TS_SCENARIO_TAG.lastIndex = 0
      let match
      while ((match = TS_SCENARIO_TAG.exec(text)) !== null) {
        tsTags.add(`${match[1]}:${match[2]}`)
      }
    }
  }

  const storyScenarios = new Set()
  for (const abs of walkFiles(
    join(root, "verification"),
    (name) => name.endsWith(".ts") || name.endsWith(".mjs"),
  )) {
    const text = readFileSync(abs, "utf8")
    STORY_SCENARIO.lastIndex = 0
    let match
    while ((match = STORY_SCENARIO.exec(text)) !== null) {
      const ruleId = match[1] ?? match[4]
      const slug = match[2] ?? match[3]
      storyScenarios.add(`${ruleId}:${slug}`)
    }
  }

  const missing = []
  for (const entry of required) {
    const rustKey = `${entry.ruleId.toLowerCase().replace("-", "_")}_${entry.slug.replace(/-/g, "_")}`
    const tsKey = `${entry.ruleId}:${entry.slug}`
    if (!rustFns.has(rustKey) && !tsTags.has(tsKey) && !storyScenarios.has(tsKey)) {
      missing.push({
        file: entry.file,
        ruleId: entry.ruleId,
        slug: entry.slug,
        expectedRust: `spec_${rustKey}`,
      })
    }
  }

  return { checked: required.length, missing }
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const root = fileURLToPath(new URL("..", import.meta.url))
  const files = process.argv.slice(2)
  const { checked, missing } = checkSpecScenarios(root, files)
  if (missing.length > 0) {
    for (const item of missing) {
      process.stderr.write(
        `missing required scenario: ${item.file} ${item.ruleId} "${item.slug}" (expected fn ${item.expectedRust}, [${item.ruleId}|test|${item.slug}], or eval story)\n`,
      )
    }
    process.exit(1)
  }
  process.stderr.write(`spec-scenarios: verified ${checked} required scenario(s)\n`)
}
