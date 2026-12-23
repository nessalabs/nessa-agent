#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { isForTests } from "./test-features.mjs"

const STILL_EMPTY = 100

export const REBUILD_BUDGETS = "scripts/architecture/rebuild-budgets.json"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")

function rustLines(directory) {
  let lines = 0
  for (const name of readdirSync(directory)) {
    const path = join(directory, name)
    if (statSync(path).isDirectory()) lines += rustLines(path)
    else if (name.endsWith(".rs")) {
      const text = readFileSync(path, "utf8")
      lines += text.split("\n").length - (text === "" || text.endsWith("\n") ? 1 : 0)
    }
  }
  return lines
}

export function crateSizes(packages) {
  return new Map(
    packages.map((pkg) => {
      const source = join(dirname(pkg.manifest_path), "src")
      return [pkg.name, existsSync(source) ? rustLines(source) : 0]
    }),
  )
}

export function rebuildCosts(packages, sizes) {
  const usedBy = new Map(packages.map((pkg) => [pkg.name, new Set()]))
  for (const pkg of packages)
    for (const dep of pkg.dependencies ?? [])
      if (!isForTests(pkg, dep)) usedBy.get(dep.name)?.add(pkg.name)
  return new Map(
    packages.map(({ name }) => {
      const reached = new Set([name])
      for (const crate of reached) for (const user of usedBy.get(crate)) reached.add(user)
      let lines = 0
      for (const crate of reached) lines += sizes.get(crate)
      return [name, { own: sizes.get(name), dependents: reached.size - 1, lines }]
    }),
  )
}

const count = (lines) => lines.toLocaleString("en-US")

const isLimit = (lines) => Number.isInteger(lines) && lines > 0

export function rebuildBudgetFailures(costs, budgets, placed) {
  const failures = []
  const over = new Map()
  if (budgets.length === 0)
    failures.push(`${REBUILD_BUDGETS}: it has no limits, so nothing is checked`)
  for (const { edit, crate, most, goal } of budgets) {
    if (!isLimit(most) || !isLimit(goal?.most)) {
      failures.push(
        `${REBUILD_BUDGETS}: "${edit}" needs "most" and its goal's "most" as whole numbers of lines`,
      )
      continue
    }
    if (!placed.has(goal?.crate)) {
      failures.push(
        `${REBUILD_BUDGETS}: the goal of "${edit}" names ${goal?.crate}, which has no layer in scripts/architecture/crate-layers.json`,
      )
      continue
    }
    const cost = costs.get(crate)
    if (goal.crate !== crate && costs.get(goal.crate)?.own > STILL_EMPTY)
      failures.push(
        `${REBUILD_BUDGETS}: "${edit}" now happens in ${goal.crate}; name it in "crate" and lower "most" to what it costs`,
      )
    else if (cost === undefined)
      failures.push(
        `${REBUILD_BUDGETS}: "${edit}" names ${crate}, which is not a crate here. Give its new name in "crate", or take the entry off if nobody makes that edit any more`,
      )
    else if (cost.lines > most) {
      const { edits = [], least = most } = over.get(crate) ?? {}
      over.set(crate, { edits: [...edits, edit], least: Math.min(least, most) })
    }
  }
  for (const [crate, { edits, least }] of over)
    failures.push(
      `crates/${crate}: an edit to it (${edits.join("; ")}) compiles ${count(costs.get(crate).lines)} lines again, over its limit of ${count(least)}. Make fewer crates depend on it: \`just rebuild-cost ${crate}\` shows its reach. Take what they need through a port in a smaller crate. If the code only grew, raise "most" in ${REBUILD_BUDGETS} and say so in the pull request`,
    )
  return failures
}

export function rebuildReport(costs, budgets, wanted) {
  const unknown = wanted.filter((name) => !costs.has(name))
  if (unknown.length > 0) throw new Error(`not a crate here: ${unknown.join(", ")}`)
  const row = (name) => {
    const { own, dependents, lines } = costs.get(name)
    return `${count(lines).padStart(9)}  ${count(own).padStart(9)}  ${String(dependents).padStart(6)}  ${name}`
  }
  const names = wanted.length > 0 ? wanted : [...costs.keys()]
  const report = [
    "Lines of our Rust compiled again after an edit to a crate",
    "",
    " compiled   its own   crates",
    ...names.sort((a, b) => costs.get(b).lines - costs.get(a).lines).map(row),
  ]
  const limits = budgets.filter(
    ({ crate }) => costs.has(crate) && (wanted.length === 0 || wanted.includes(crate)),
  )
  if (limits.length > 0)
    report.push(
      "",
      "      now      limit       goal  edit",
      ...limits.map(({ edit, crate, most, goal }) =>
        [costs.get(crate).lines, most, goal.most]
          .map((lines) => count(lines).padStart(9))
          .concat(edit)
          .join("  "),
      ),
    )
  return report.join("\n")
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  )
  const costs = rebuildCosts(metadata.packages, crateSizes(metadata.packages))
  const budgets = JSON.parse(readFileSync(join(root, REBUILD_BUDGETS), "utf8"))
  try {
    console.log(rebuildReport(costs, budgets, process.argv.slice(2)))
  } catch (error) {
    console.error(error.message)
    process.exit(1)
  }
}
