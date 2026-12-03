import { execFileSync } from "node:child_process"
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs"
import { dirname, join, relative } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"

export const HOME = "nessalabs/nessa-agent"
export const OUTCOMES = new Set(["port", "leader", "replica", "disabled", "client"])
export const SPECIAL_STEPS = {
  models:
    "the state models' negative controls and witnesses, run by the state-models job",
  "es-contract-suite": "the event-stream contract suite, run in that repository's CI",
  "two-replica": "verification/desktop/scripts/two-replica.mjs",
}

const isDir = (entry) => entry.endsWith("/")
const covers = (entry, path) => (isDir(entry) ? path.startsWith(entry) : path === entry)
const sorted = (values) => [...values].sort()

export function claims(table, path) {
  const found = []
  for (const [phase, row] of Object.entries(table.phases)) {
    if (row.repository !== HOME) continue
    for (const entry of [...row.owns, ...row.creates])
      if (covers(entry, path)) found.push({ phase, entry })
  }
  return found.sort((a, b) => b.entry.length - a.entry.length)
}

export function ownerOf(table, path) {
  return claims(table, path)[0]?.phase ?? null
}

export function consumedBy(table, phase) {
  const seen = new Set()
  const visit = (name) => {
    for (const next of table.phases[name]?.consumes ?? [])
      if (!seen.has(next)) {
        seen.add(next)
        visit(next)
      }
  }
  visit(phase)
  return seen
}

export function partitionViolations(table, present) {
  const failures = []
  const holder = new Map()
  for (const [phase, row] of Object.entries(table.phases)) {
    for (const name of row.consumes)
      if (!table.phases[name]) failures.push(`${phase}: consumes unknown phase ${name}`)
    if (consumedBy(table, phase).has(phase)) failures.push(`${phase}: consumes itself`)
    if (row.repository !== HOME) continue
    for (const entry of [...row.owns, ...row.creates]) {
      if (holder.has(entry))
        failures.push(`${entry}: owned by ${holder.get(entry)} and ${phase}`)
      holder.set(entry, phase)
      if (table.ledgers.some((ledger) => covers(entry, ledger) || covers(ledger, entry)))
        failures.push(
          `${entry}: a ledger file is append-only and owned by no phase (${phase})`,
        )
    }
    for (const entry of row.owns)
      if (!present(entry))
        failures.push(
          `${entry}: ${phase} owns a path that does not exist; list a new path under creates`,
        )
    for (const stub of row.stubs) {
      const owner = ownerOf(table, stub)
      if (!owner || owner === phase)
        failures.push(`${stub}: a stub of ${phase} must be owned by a later phase`)
      else if (!consumedBy(table, owner).has(phase))
        failures.push(
          `${stub}: ${phase} stubs it for ${owner}, which does not consume ${phase}`,
        )
    }
  }
  return failures
}

export function laneViolations(table, phase, changed) {
  const row = table.phases[phase]
  if (!row) return [`unknown phase ${phase}`]
  const failures = []
  for (const path of changed) {
    if (table.ledgers.includes(path)) continue
    if (row.stubs.includes(path)) continue
    const owner = ownerOf(table, path)
    if (owner === phase) continue
    failures.push(
      `${path}: ${owner ? `owned by ${owner}` : "owned by no phase"}, not ${phase}`,
    )
  }
  return failures
}

export function ledgerViolations(table, phase, patches) {
  const failures = []
  for (const [path, patch] of patches) {
    if (!table.ledgers.includes(path)) continue
    if (patch === null) {
      failures.push(`${path}: a ledger file is append-only; its diff could not be read`)
      continue
    }
    for (const hunk of patch.split(/^@@[^\n]*$/m)) {
      const lines = hunk.split("\n")
      const removed = lines.filter(
        (line) => line.startsWith("-") && !line.startsWith("---"),
      )
      const added = lines.filter(
        (line) => line.startsWith("+") && !line.startsWith("+++"),
      )
      for (const line of removed) {
        const kept = tokens(line)
        if (!added.some((next) => kept.every((token) => tokens(next).includes(token))))
          failures.push(
            `${path}: a ledger file only grows; "${line.slice(1).trim()}" was removed or changed`,
          )
      }
      if (path !== "Cargo.toml") continue
      const before = new Set(removed.flatMap(tokens))
      for (const token of added.flatMap(tokens)) {
        const member = /^"(crates\/[^"]+)"$/.exec(token)
        if (
          member &&
          !before.has(token) &&
          ownerOf(table, `${member[1]}/Cargo.toml`) !== phase
        )
          failures.push(
            `Cargo.toml: ${phase} adds workspace member ${member[1]}, a crate it does not own`,
          )
      }
    }
  }
  return failures
}

const tokens = (line) => line.slice(1).match(/"[^"]*"|[^\s,[\]]+/g) ?? []

export function dependencyViolations(table, phase, packages, onMain) {
  const allowed = consumedBy(table, phase)
  const failures = []
  const byDir = new Map(packages.map((pkg) => [pkg.dir, pkg]))
  for (const pkg of packages) {
    if (ownerOf(table, `${pkg.dir}/Cargo.toml`) !== phase) continue
    for (const dependency of pkg.paths) {
      if (onMain.has(dependency) || !byDir.has(dependency)) continue
      const owner = ownerOf(table, `${dependency}/Cargo.toml`)
      if (owner === phase || allowed.has(owner)) continue
      failures.push(
        `${pkg.dir}: depends on ${dependency}, which is not on main and not provided by a phase ${phase} consumes`,
      )
    }
  }
  return failures
}

const inventoryPatterns = {
  store: /\bnessa_local_database::open\b|\bopen_encrypted\b|\brusqlite::Connection::open/,
  loop: /\btokio::spawn\b/,
  map: /\bMutex<\s*(?:std::collections::)?Hash(?:Map|Set)\b/,
}

export function withoutTestModules(masked) {
  let text = masked
  for (;;) {
    const match = /#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{/.exec(text)
    if (!match) return text
    let depth = 0
    let end = match.index + match[0].length - 1
    for (; end < text.length; end += 1) {
      if (text[end] === "{") depth += 1
      else if (text[end] === "}" && --depth === 0) break
    }
    const blank = text.slice(match.index, end + 1).replace(/[^\n]/g, " ")
    text = text.slice(0, match.index) + blank + text.slice(end + 1)
  }
}

export function inventoryHits(path, source) {
  path = normalizedPath(path)
  if (/(?:^|\/)tests?(?:\/|\.rs$)/.test(path)) return []
  if (path.startsWith("crates/nessa-local-database/")) return []
  const code = withoutTestModules(maskRustNonCode(source))
  const kinds = []
  if (inventoryPatterns.store.test(code)) kinds.push("store")
  if (
    path.startsWith("crates/nessa-server/src/composition/") &&
    inventoryPatterns.loop.test(code)
  )
    kinds.push("boot loop")
  if (/\/application(?:\/|\.rs$)/.test(path) && inventoryPatterns.map.test(code))
    kinds.push("process-local map")
  return kinds
}

export function inventoryViolations(table, sources, present) {
  const failures = []
  const sited = new Set()
  const ids = new Set()
  for (const row of table.outcomes) {
    if (ids.has(row.id)) failures.push(`outcome ${row.id}: listed twice`)
    ids.add(row.id)
    const home = (row.repository ?? HOME) === HOME
    for (const site of row.sites) {
      sited.add(site)
      if (home && !present(site))
        failures.push(`outcome ${row.id}: ${site} does not exist`)
    }
    if (!row.parts?.length) failures.push(`outcome ${row.id}: has no outcome`)
    for (const part of row.parts ?? []) {
      if (!OUTCOMES.has(part.outcome))
        failures.push(
          `outcome ${row.id}: "${part.outcome}" is not one of ${sorted(OUTCOMES).join(", ")}`,
        )
      if (part.phase && !table.phases[part.phase])
        failures.push(`outcome ${row.id}: names unknown phase ${part.phase}`)
      if (part.outcome !== "port") continue
      if (!part.phase || !part.ports?.length) {
        failures.push(`outcome ${row.id}: a port outcome names its port and phase`)
        continue
      }
      const reach = new Set([part.phase, ...consumedBy(table, part.phase)])
      for (const port of part.ports)
        if (![...reach].some((phase) => table.phases[phase].provides.includes(port)))
          failures.push(
            `outcome ${row.id}: ${port} is provided by neither ${part.phase} nor a phase it consumes`,
          )
    }
  }
  for (const [path, source] of sources)
    for (const kind of inventoryHits(path, source))
      if (!sited.has(path))
        failures.push(
          `${path}: a ${kind} with no row in docs/design/logical-gateway/phases.json outcomes`,
        )
  return failures
}

export function stressViolations(table, phase, stepExists) {
  const failures = []
  for (const [name, row] of Object.entries(table.phases)) {
    if (!row.stress?.length) failures.push(`${name}: names no stress step (contract 21)`)
    if (phase !== name) continue
    for (const step of row.stress) {
      if (step === "models" || step === "es-contract-suite") continue
      if (!stepExists(step))
        failures.push(`${name}: stress step ${step} does not exist in this tree`)
    }
  }
  return failures
}

export function renderOutcomes(table) {
  const words = {
    port: (part) =>
      `Port ${part.ports.map((port) => `\`${port}\``).join(" + ")}, ${part.phase}`,
    leader: (part) => `Leader-scoped${part.phase ? `, ${part.phase}` : ""}`,
    replica: () => "Per replica",
    disabled: (part) => `Disabled hosted${part.phase ? ` until ${part.phase}` : ""}`,
    client: () => "Not gateway state",
  }
  const cell = (text) =>
    String(text ?? "")
      .replaceAll("|", "\\|")
      .replaceAll("\n", " ")
  const lines = [
    "# Store outcomes for one logical gateway per organization",
    "",
    "Generated from [phases.json](phases.json) by `node scripts/architecture/phase-table.mjs --write-outcomes`; edit the JSON, not this file. Every durable store, process-local authority and boot loop of the gateway, each with its outcome under [ADR 1705](../../adr/todo/1705-logical-gateway-per-organization.md). `pnpm architecture` refuses a store, boot loop or process-local map in the code that has no row here.",
    "",
    "| # | Item | Sites | Outcome | Details |",
    "| --- | --- | --- | --- | --- |",
  ]
  for (const row of table.outcomes) {
    const outcome = row.parts
      .map((part) => `${part.what ? `${part.what}: ` : ""}${words[part.outcome](part)}`)
      .join("; ")
    const sites = row.sites.map((site) => `\`${site}\``).join(", ")
    const repository =
      row.repository && row.repository !== HOME ? `${row.repository} ` : ""
    const details = [row.text, row.note].filter(Boolean).join(". ")
    lines.push(
      `| ${row.id} | ${cell(row.item)} | ${repository}${cell(sites)} | ${cell(outcome)} | ${cell(details)} |`,
    )
  }
  return `${lines.join("\n")}\n`
}

function rustSources(root) {
  const files = new Map()
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const path = join(dir, name)
      if (statSync(path).isDirectory()) walk(path)
      else if (name.endsWith(".rs"))
        files.set(normalizedPath(relative(root, path)), readFileSync(path, "utf8"))
    }
  }
  for (const crate of readdirSync(join(root, "crates"))) {
    const source = join(root, "crates", crate, "src")
    if (existsSync(source)) walk(source)
  }
  return files
}

export function treeChecks(root) {
  const table = JSON.parse(
    readFileSync(join(root, "docs/design/logical-gateway/phases.json"), "utf8"),
  )
  const present = (entry) => existsSync(join(root, entry))
  const failures = [
    ...partitionViolations(table, present),
    ...inventoryViolations(table, rustSources(root), present),
    ...stressViolations(table, null, () => true),
  ]
  const outcomes = join(root, "docs/design/logical-gateway/storage-outcomes.md")
  if (!existsSync(outcomes) || readFileSync(outcomes, "utf8") !== renderOutcomes(table))
    failures.push(
      "docs/design/logical-gateway/storage-outcomes.md: out of date; run node scripts/architecture/phase-table.mjs --write-outcomes",
    )
  return { table, failures }
}

function stepExists(root, step) {
  if (step === "two-replica") return existsSync(join(root, SPECIAL_STEPS["two-replica"]))
  const file = join(root, "verification/desktop/scripts/stress-steps", `${step}.mjs`)
  return existsSync(file) && /^export const plan\b/m.test(readFileSync(file, "utf8"))
}

function cratePackages(root) {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      encoding: "utf8",
    }),
  )
  return metadata.packages.map((pkg) => ({
    dir: normalizedPath(relative(root, dirname(pkg.manifest_path))),
    paths: pkg.dependencies
      .filter((dependency) => dependency.path)
      .map((dependency) => normalizedPath(relative(root, dependency.path))),
  }))
}

export function phaseChecks(root, phase, files) {
  const { table, failures } = treeChecks(root)
  const changed = files.flatMap((file) =>
    [file.filename, file.previous_filename].filter(Boolean),
  )
  const added = new Set(
    files.filter((file) => file.status === "added").map((file) => file.filename),
  )
  const packages = cratePackages(root)
  const onMain = new Set(
    packages.map((pkg) => pkg.dir).filter((dir) => !added.has(`${dir}/Cargo.toml`)),
  )
  return [
    ...failures,
    ...laneViolations(table, phase, changed),
    ...ledgerViolations(
      table,
      phase,
      files.map((file) => [file.filename, file.patch ?? null]),
    ),
    ...dependencyViolations(table, phase, packages, onMain),
    ...stressViolations(table, phase, (step) => stepExists(root, step)),
  ]
}

async function main() {
  const root = join(dirname(fileURLToPath(import.meta.url)), "../..")
  const args = process.argv.slice(2)
  if (args[0] === "--write-outcomes") {
    const { writeFileSync } = await import("node:fs")
    const table = JSON.parse(
      readFileSync(join(root, "docs/design/logical-gateway/phases.json"), "utf8"),
    )
    writeFileSync(
      join(root, "docs/design/logical-gateway/storage-outcomes.md"),
      renderOutcomes(table),
    )
    return 0
  }
  const phase = args[args.indexOf("--phase") + 1]
  const filesPath = args[args.indexOf("--pr-files") + 1]
  if (!args.includes("--phase") || !args.includes("--pr-files") || !phase || !filesPath) {
    console.error(
      "usage: node scripts/architecture/phase-table.mjs --write-outcomes | --phase P2-n --pr-files <gh api pulls/N/files JSON>",
    )
    return 2
  }
  const failures = phaseChecks(root, phase, JSON.parse(readFileSync(filesPath, "utf8")))
  if (failures.length) {
    console.error(`phase ${phase} check failed:\n`)
    for (const line of failures) console.error(`  ${line}`)
    return 1
  }
  console.log(`phase ${phase} check passed`)
  return 0
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href)
  process.exitCode = await main()
