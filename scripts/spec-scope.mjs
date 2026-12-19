#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"

import { REPLAY_SOURCES } from "./state-docs/replays/manifest.mjs"

const MODELS = /^(docs\/state\/|scripts\/state-docs\/)/
const EVIDENCE =
  /^(design\/features\/|scripts\/spec-evidence\.sh$|scripts\/spec-scope\.mjs$|\.config\/nextest\.toml$)|_proofs\.rs$/
const CHECK = "fn (spec|prop|proof)_[a-z][a-z0-9]*_[0-9]+"
const KANI_PROOF = "#\\[kani::proof\\]"
const BINDING = /^\s*Model rules:\s*(.+)$/

function grepCrates(root, pattern) {
  let listed = ""
  try {
    listed = execFileSync(
      "git",
      ["-C", root, "grep", "-lE", pattern, "--", "crates/*.rs"],
      { encoding: "utf8" },
    )
  } catch (error) {
    if (error.status !== 1) throw error
  }
  return [
    ...new Set(
      listed
        .split("\n")
        .filter(Boolean)
        .map((file) => file.split("/")[1]),
    ),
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
    for (const line of readFileSync(file, "utf8").split("\n")) {
      const found = line.match(BINDING)
      if (!found) continue
      for (const binding of found[1].split(",")) pages.add(binding.trim().split("#")[0])
    }
  }
  return [...pages].filter(Boolean).sort()
}

const KANI_TOOLING = /^(scripts\/spec-evidence\.sh$|scripts\/spec-scope\.mjs$)/

export function scope(
  changed,
  crates,
  pages,
  replayFiles = REPLAY_SOURCES,
  kani = [],
) {
  const models = changed.some((file) => MODELS.test(file))
  const evidence =
    models ||
    changed.some(
      (file) =>
        EVIDENCE.test(file) ||
        replayFiles.includes(file) ||
        crates.some((crate) => file.startsWith(`crates/${crate}/`)),
    )
  const probes =
    models || pages.length === 0
      ? "--registered"
      : pages.map((page) => `--page=${page}`).join(" ")
  const kaniCrates = changed.some((file) => KANI_TOOLING.test(file))
    ? [...kani]
    : kani.filter((crate) =>
        changed.some((file) => file.startsWith(`crates/${crate}/`)),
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
