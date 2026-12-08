#!/usr/bin/env node
import { readFileSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

const here = dirname(fileURLToPath(import.meta.url))
export const STEPS = join(here, "../../desktop/scripts/stress-steps")
export const TAGS = join(here, "stress-tags.json")

const STEP = /^\d{3} ([A-Za-z][A-Za-z0-9-]*)\b/

export function readTags(path = TAGS) {
  return JSON.parse(readFileSync(path, "utf8"))
}

export function stepKind(entry) {
  return STEP.exec(entry.name ?? "")?.[1] ?? null
}

export function outcome(entry) {
  if (entry.skipped || entry.cannotRun) return "skipped"
  return entry.ok ? "passed" : "failed"
}

const ILLEGAL = /[^\u0009\u000A\u000D\u0020-\uD7FF\uE000-\uFFFD\u{10000}-\u{10FFFF}]/gu

const escape = (text) =>
  String(text)
    .replace(ILLEGAL, "\uFFFD")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")

function testcase(name, entry) {
  const state = outcome(entry)
  const head = `    <testcase classname="conversation-stress" name="${escape(name)}"`
  if (state === "passed") return `${head}/>`
  if (state === "skipped")
    return `${head}><skipped message="${escape(entry.skipped || entry.error || "not run")}"/></testcase>`
  const said = [...(entry.failures ?? []), ...(entry.error ? [entry.error] : [])]
  return `${head}><failure message="${escape(said[0] ?? "failed")}">${escape(said.join("\n"))}</failure></testcase>`
}

export function junit(runs, tags) {
  const suites = runs.map(({ label, result }) => {
    const cases = []
    for (const entry of result.results ?? []) {
      const where = [label, entry.name, entry.engine].filter(Boolean).join(" ")
      cases.push(testcase(`stress ${where}`, entry))
      for (const tag of tags[stepKind(entry)] ?? [])
        cases.push(testcase(`[${tag.rule}|test|${tag.scenario}] stress ${where}`, entry))
    }
    return `  <testsuite name="${escape(label)}" tests="${cases.length}">\n${cases.join("\n")}\n  </testsuite>`
  })
  return `<?xml version="1.0" encoding="UTF-8"?>\n<testsuites>\n${suites.join("\n")}\n</testsuites>\n`
}

function main(argv) {
  const at = argv.indexOf("--out")
  if (at < 0 || !argv[at + 1]) throw new Error("--out FILE is required")
  const out = argv[at + 1]
  const runs = argv
    .filter((_, index) => index !== at && index !== at + 1)
    .map((arg) => {
      const split = arg.indexOf("=")
      if (split < 1) throw new Error(`expected label=result.json, got ${arg}`)
      const label = arg.slice(0, split)
      return { label, result: JSON.parse(readFileSync(arg.slice(split + 1), "utf8")) }
    })
  writeFileSync(out, junit(runs, readTags()))
  console.error(`${runs.length} stress runs -> ${out}`)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2))
