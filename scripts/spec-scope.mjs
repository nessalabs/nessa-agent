#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"

import { parseFeatureRules } from "./architecture/feature-rules.mjs"
import { REPLAY_SOURCES } from "./state-docs/replays/manifest.mjs"

const MODELS = /^(docs\/state\/|scripts\/state-docs\/)/
const EVIDENCE =
  /^(design\/features\/|scripts\/spec-evidence\.sh$|scripts\/spec-scope\.mjs$|\.config\/nextest\.toml$)|_proofs\.rs$/
const CHECK = "fn (spec|prop|proof)_[a-z][a-z0-9]*_[0-9]+"
export const CHECK_FN_PATTERN =
  /\bfn\s+(spec|prop|proof)_([a-z][a-z0-9]*)_([0-9]+)[a-z0-9_]*/g
const KANI_PROOF = "#\\[kani::proof\\]"
export const KANI_PROOF_PATTERN = /#\[kani::proof\]/

export function crateFromPath(file) {
  if (file.startsWith("src-tauri/")) return "nessa-app"
  const parts = file.split("/")
  return parts[0] === "crates" && parts.length > 2 ? parts[1] : null
}

function grepCrates(root, pattern) {
  let listed = ""
  try {
    listed = execFileSync(
      "git",
      ["-C", root, "grep", "-lE", pattern, "--", "crates/*.rs", "src-tauri/*.rs"],
      { encoding: "utf8" },
    )
  } catch (error) {
    if (error.status !== 1) throw error
  }
  return [
    ...new Set(listed.split("\n").filter(Boolean).map(crateFromPath).filter(Boolean)),
  ].sort()
}

export function checkedCrates(root) {
  return grepCrates(root, CHECK)
}

export function provedCrates(root) {
  return grepCrates(root, KANI_PROOF)
}

function featureFiles(directory) {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name)
    if (entry.isDirectory()) return featureFiles(path)
    return entry.name.endsWith(".md") ? [path] : []
  })
}

export function boundPages(root) {
  const pages = new Set()
  for (const file of featureFiles(join(root, "design/features"))) {
    for (const page of parseFeatureRules(readFileSync(file, "utf8")).modelPages) {
      pages.add(page)
    }
  }
  return [...pages].sort()
}

const KANI_TOOLING = /^(scripts\/spec-evidence\.sh$|scripts\/spec-scope\.mjs$)/

function matchesCrateFile(file, crate) {
  if (crate === "nessa-app") return file.startsWith("src-tauri/")
  return file.startsWith(`crates/${crate}/`)
}

export function scope(
  changed,
  crates,
  pages,
  replayFiles = REPLAY_SOURCES,
  kani = [],
  affectedCrates = null,
) {
  const models = changed.some((file) => MODELS.test(file))
  const evidence =
    models ||
    changed.some(
      (file) =>
        EVIDENCE.test(file) ||
        replayFiles.includes(file) ||
        crates.some((crate) => matchesCrateFile(file, crate)),
    )
  const probes =
    models || pages.length === 0
      ? "--registered"
      : pages.map((page) => `--page=${page}`).join(" ")
  const affectedSet = affectedCrates ? new Set(affectedCrates) : null
  const kaniCrates = changed.some((file) => KANI_TOOLING.test(file))
    ? [...kani]
    : kani.filter(
        (crate) =>
          changed.some((file) => matchesCrateFile(file, crate)) ||
          Boolean(affectedSet?.has(crate)),
      )
  return { models, evidence, probes, kaniCrates }
}

export function outputs({ models, evidence, probes, kaniCrates = [] }) {
  return `models=${models}\nevidence=${evidence}\nprobes=${probes}\nkani_crates=${kaniCrates.join(" ")}\n`
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = process.cwd()
  const [list] = process.argv.slice(2)
  const proved = provedCrates(root)
  const result =
    list === "--all"
      ? { models: true, evidence: true, probes: "--registered", kaniCrates: proved }
      : scope(
          readFileSync(list, "utf8").split("\n").filter(Boolean),
          checkedCrates(root),
          boundPages(root),
          REPLAY_SOURCES,
          proved,
        )
  process.stdout.write(outputs(result))
}
