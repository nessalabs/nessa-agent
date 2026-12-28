#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs"
import { dirname, join, relative } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { isForTests } from "./test-features.mjs"

const STILL_EMPTY = 100

export const REBUILD_BUDGETS = "scripts/architecture/rebuild-budgets.json"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")

function countLines(text) {
  return text.split("\n").length - (text === "" || text.endsWith("\n") ? 1 : 0)
}

function rustLines(directory) {
  let lines = 0
  for (const name of readdirSync(directory)) {
    const path = join(directory, name)
    if (statSync(path).isDirectory()) lines += rustLines(path)
    else if (name.endsWith(".rs")) {
      lines += countLines(readFileSync(path, "utf8"))
    }
  }
  return lines
}

export function crateSizes(packages, sources = null, workspaceRoot = root) {
  if (sources) {
    const byPrefix = new Map()
    for (const [path, text] of sources) {
      const marker = path.indexOf("/src/")
      if (marker < 0 || !path.endsWith(".rs")) continue
      const prefix = path.slice(0, marker + 4)
      byPrefix.set(prefix, (byPrefix.get(prefix) ?? 0) + countLines(text))
    }
    return new Map(
      packages.map((pkg) => {
        const prefix = relative(
          workspaceRoot,
          join(dirname(pkg.manifest_path), "src"),
        ).replaceAll("\\", "/")
        return [pkg.name, byPrefix.get(prefix) ?? 0]
      }),
    )
  }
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

export function ratchetBudgets(costs, budgets, { headroom = 0.05, step = 1000 } = {}) {
  return budgets.map((entry) => {
    const cost = costs.get(entry.crate)
    if (!cost) return entry
    const target = Math.ceil((cost.lines * (1 + headroom)) / step) * step
    return {
      ...entry,
      most: Math.max(entry.most, target),
    }
  })
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const args = process.argv.slice(2)
  const ratchetIndex = args.indexOf("--ratchet")
  const ratchet = ratchetIndex !== -1
  let headroom = 0.05
  const wanted = []
  for (let i = 0; i < args.length; i += 1) {
    if (args[i] === "--ratchet") continue
    if (args[i] === "--headroom") {
      headroom = Number(args[i + 1])
      if (!Number.isFinite(headroom) || headroom < 0) {
        console.error("--headroom must be a non-negative number (e.g. 0.05)")
        process.exit(2)
      }
      i += 1
      continue
    }
    wanted.push(args[i])
  }
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  )
  const costs = rebuildCosts(metadata.packages, crateSizes(metadata.packages))
  const budgetsPath = join(root, REBUILD_BUDGETS)
  const budgets = JSON.parse(readFileSync(budgetsPath, "utf8"))
  if (ratchet) {
    const updated = ratchetBudgets(costs, budgets, { headroom })
    const { writeFileSync } = await import("node:fs")
    writeFileSync(budgetsPath, `${JSON.stringify(updated, null, 2)}\n`, "utf8")
    console.log(
      `Ratcheted ${updated.length} budgets in ${REBUILD_BUDGETS} with ${Math.round(headroom * 100)}% headroom.`,
    )
    process.exit(0)
  }
  try {
    console.log(rebuildReport(costs, budgets, wanted))
  } catch (error) {
    console.error(error.message)
    process.exit(1)
  }
}
