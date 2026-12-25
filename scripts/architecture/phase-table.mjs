import { execFileSync } from "node:child_process"
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs"
import { dirname, join, relative } from "node:path"
import { fileURLToPath, pathToFileURL } from "node:url"
import { maskRustNonCode, normalizedPath } from "./rust-boundaries.mjs"
import { addedAllowlistEntries } from "./vendor-placement.mjs"

export const HOME = "nessalabs/nessa-agent"
export const OUTCOMES = new Set(["port", "leader", "replica", "disabled", "client"])
export const SPECIAL_STEPS = {
  models:
    "the state models' negative controls and witnesses, run by the model-controls job",
  "es-contract-suite": "the event-stream contract suite, run in that repository's CI",
}
export const SPECIAL_STEP_PATHS = {
  "two-replica": "verification/eval/enterprise/stories/pair-leader-zombie.ts",
  "enterprise-chaos":
    "verification/eval/enterprise/stories/enterprise-chaos-under-faults.ts",
  "enterprise-of-one": "verification/eval/enterprise/stories/enterprise-of-one.ts",
  "enterprise-join": "verification/eval/enterprise/stories/enterprise-join.ts",
  "authority-down": "verification/eval/enterprise/stories/authority-down.ts",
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
  const provider = new Map()
  for (const [phase, row] of Object.entries(table.phases)) {
    for (const name of row.consumes)
      if (!table.phases[name]) failures.push(`${phase}: consumes unknown phase ${name}`)
    if (consumedBy(table, phase).has(phase)) failures.push(`${phase}: consumes itself`)
    for (const port of row.provides) {
      if (provider.has(port))
        failures.push(`${port}: provided by ${provider.get(port)} and ${phase}`)
      provider.set(port, phase)
    }
    if (row.repository !== HOME) continue
    for (const entry of [...row.owns, ...row.creates]) {
      if (holder.has(entry))
        failures.push(`${entry}: owned by ${holder.get(entry)} and ${phase}`)
      holder.set(entry, phase)
    }
    for (const entry of [...row.owns, ...row.creates])
      for (const outer of claims(table, entry).filter(
        (claim) => claim.entry !== entry && claim.phase !== phase,
      ))
        if (!ordered(table, phase, outer.phase))
          failures.push(
            `${entry}: ${phase} claims a path inside ${outer.entry} of ${outer.phase}, and neither phase consumes the other`,
          )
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

const ordered = (table, a, b) =>
  consumedBy(table, a).has(b) || consumedBy(table, b).has(a)

export const OUTCOME_DIR = "docs/design/logical-gateway/outcomes"
export const ALLOWLIST_DIR = "docs/design/logical-gateway/allowlist"
export const TABLE = "docs/design/logical-gateway/phases.json"

export function laneViolations(table, phase, changed, added = new Set()) {
  const row = table.phases[phase]
  if (!row) return [`unknown phase ${phase}`]
  const before = consumedBy(table, phase)
  const failures = []
  for (const path of changed) {
    const owner = ownerOf(table, path)
    if (!owner || owner === phase || before.has(owner)) continue
    if (row.stubs.includes(path) && added.has(path)) continue
    const relation = consumedBy(table, owner).has(phase)
      ? "a later phase"
      : "a phase that may run beside it"
    failures.push(`${path}: owned by ${owner}, ${relation}; not ${phase}`)
  }
  return failures
}

export function titlePhase(title) {
  const found = /^\s*(?:(P2-[0-6H]|P3-[1-6])|(ENT-[0-8])[ab]?)\s*:/.exec(title ?? "")
  return found?.[1] ?? found?.[2] ?? null
}

export function untitledViolations(table, changed) {
  const named = new Set()
  for (const path of changed)
    for (const row of Object.values(table.phases))
      if (
        row.repository === HOME &&
        row.done !== true &&
        row.creates.some((entry) => covers(entry, path))
      )
        named.add(ownerOf(table, path))
  return [...named].map(
    (phase) =>
      `this pull request adds files only ${phase} creates; start its title with "${phase}: "`,
  )
}

const inventoryPatterns = {
  store: [
    /\bnessa_local_database::open\w*\b/,
    /\bopen_encrypted\b/,
    /\buse\s+(?:::)?nessa_local_database::\{[^}]*\bopen\w*\b/,
    /\b(?:PgPool|PgPoolOptions|PgConnection)\b/,
    /\b(?:tokio_postgres|deadpool_postgres)::/,
  ],
  connection: /\bConnection::open\w*\b/,
  sqlite: /\b(?:rusqlite|nessa_local_database)\b/,
  loop: /\b(?:tokio::spawn|task::spawn|thread::spawn|JoinSet)\b/,
  map: /\b(?:Mutex|RwLock)<\s*(?:std::collections::)?(?:Hash|BTree)(?:Map|Set)\b/,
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
  if (
    inventoryPatterns.store.some((pattern) => pattern.test(code)) ||
    (inventoryPatterns.connection.test(code) && inventoryPatterns.sqlite.test(code))
  )
    kinds.push("store")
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
    const checked = (row.repository ?? HOME) === HOME
    for (const site of row.sites) {
      sited.add(site)
      if (checked && !present(site))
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
          `${path}: a ${kind} with no row in docs/design/logical-gateway/outcomes/`,
        )
  return failures
}

export function stressViolations(table, phase, stepExists) {
  const failures = []
  for (const [name, row] of Object.entries(table.phases)) {
    if (!row.stress?.length) failures.push(`${name}: names no stress step (contract 21)`)
    if (phase !== name) continue
    for (const step of row.stress) {
      if (Object.hasOwn(SPECIAL_STEPS, step)) continue
      if (!stepExists(step))
        failures.push(`${name}: stress step ${step} does not exist in this tree`)
    }
  }
  return failures
}

export const PLACEHOLDER = /^\s*export const placeholder =\s*"([^"]+)"/m

export function doneViolations(table, readStep) {
  const failures = []
  for (const [name, row] of Object.entries(table.phases)) {
    if (typeof row.done !== "boolean")
      failures.push(`${name}: "done" must be true or false`)
    if (row.done !== true) continue
    for (const step of row.stress) {
      if (Object.hasOwn(SPECIAL_STEPS, step)) continue
      const source = readStep(step)
      if (source === null)
        failures.push(`${name}: done, but stress step ${step} does not exist`)
      else if (PLACEHOLDER.test(source))
        failures.push(
          `${name}: done, but stress step ${step} is still a placeholder (${stepPath(step)})`,
        )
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
    "Generated from the phase files in [outcomes/](outcomes/) by `node scripts/architecture/phase-table.mjs --write-outcomes`; edit the JSON, not this file. Rows are filed under the phase that carries them out; any pull request may add a row or move a site. Every durable store, process-local authority and boot loop of the gateway, each with its outcome under [ADR 1705](../../adr/todo/1705-logical-gateway-per-organization.md). `pnpm architecture` refuses a store, boot loop or process-local map in the code that has no row here.",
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

export const OUTCOME_PAGE = "docs/design/logical-gateway/storage-outcomes.md"

export function loadTable(root) {
  const table = JSON.parse(readFileSync(join(root, TABLE), "utf8"))
  table.outcomes = []
  for (const [phase, row] of Object.entries(table.phases)) {
    const file = join(root, OUTCOME_DIR, `${phase}.json`)
    if (row.repository !== HOME || !existsSync(file)) continue
    for (const outcome of JSON.parse(readFileSync(file, "utf8")))
      table.outcomes.push({ ...outcome, home: phase })
  }
  table.outcomes.sort(outcomeOrder)
  return table
}

const OUTCOME_GROUPS = ["S", "N", "A", "B", "C"]

export function outcomeOrder(a, b) {
  const key = (id) => {
    const [, group, number, suffix] = /^([A-Z]+)(\d*)(.*)$/.exec(id) ?? [, id, "", ""]
    const rank = OUTCOME_GROUPS.indexOf(group)
    return [rank < 0 ? OUTCOME_GROUPS.length : rank, group, Number(number), suffix]
  }
  const [x, y] = [key(a.id), key(b.id)]
  for (let at = 0; at < x.length; at += 1)
    if (x[at] !== y[at]) return x[at] < y[at] ? -1 : 1
  return 0
}

export function treeChecks(root) {
  const table = loadTable(root)
  const present = (entry) => existsSync(join(root, entry))
  const failures = [
    ...partitionViolations(table, present),
    ...inventoryViolations(table, rustSources(root), present),
    ...stressViolations(table, null, () => true),
    ...doneViolations(table, (step) => readStep(root, step)),
  ]
  const page = join(root, OUTCOME_PAGE)
  if (
    !existsSync(page) ||
    readFileSync(page, "utf8").replaceAll("\r\n", "\n") !== renderOutcomes(table)
  )
    failures.push(
      `${OUTCOME_PAGE}: out of date; run node scripts/architecture/phase-table.mjs --write-outcomes`,
    )
  return { table, failures }
}

export function stepPath(step) {
  return (
    (Object.hasOwn(SPECIAL_STEP_PATHS, step) ? SPECIAL_STEP_PATHS[step] : null) ??
    `verification/desktop/scripts/stress-steps/${step}.mjs`
  )
}

function stepExists(root, step) {
  return existsSync(join(root, stepPath(step)))
}

function readStep(root, step) {
  return stepExists(root, step) ? readFileSync(join(root, stepPath(step)), "utf8") : null
}

export function changedFiles(nameStatus) {
  const files = []
  for (const line of nameStatus.split("\n")) {
    if (!line.trim()) continue
    const [status, ...paths] = line.split("\t")
    files.push({ status: status[0], paths: paths.map(normalizedPath) })
  }
  return files
}

export function newPaths(files) {
  return new Set(
    files
      .filter((file) => ["A", "R", "C"].includes(file.status))
      .map((file) => file.paths.at(-1)),
  )
}

const git = (root, args) =>
  execFileSync("git", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 })

function diffOf(root, base) {
  const files = changedFiles(
    git(root, ["diff", "--name-status", "-M", "-l0", base, "HEAD"]),
  )
  return {
    changed: files.flatMap((file) => file.paths),
    added: newPaths(files),
    renamedFrom: new Map(
      files
        .filter(({ status }) => status === "R")
        .map(({ paths: [from, to] }) => [to, from]),
    ),
  }
}

const quietGit = (root, args) =>
  execFileSync("git", args, {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 1 << 28,
    stdio: ["ignore", "pipe", "ignore"],
  })

function hasTable(root, ref) {
  try {
    quietGit(root, ["cat-file", "-e", `${ref}:${TABLE}`])
    return true
  } catch {
    return false
  }
}

function allowlistAt(root, ref) {
  let names = []
  try {
    names = quietGit(root, ["ls-tree", "--name-only", `${ref}:${ALLOWLIST_DIR}`]).split(
      "\n",
    )
  } catch {
    return []
  }
  return names
    .filter((name) => name.endsWith(".json"))
    .flatMap((name) =>
      JSON.parse(quietGit(root, ["show", `${ref}:${ALLOWLIST_DIR}/${name}`])),
    )
}

function laneTable(root, base) {
  if (!hasTable(root, base)) return loadTable(root)
  return JSON.parse(quietGit(root, ["show", `${base}:${TABLE}`]))
}

export function phaseChecks(root, phase, base) {
  const { table, failures } = treeChecks(root)
  const { changed, added } = diffOf(root, base)
  return [
    ...failures,
    ...laneViolations(laneTable(root, base), phase, changed, added),
    ...stressViolations(table, phase, (step) => stepExists(root, step)),
  ]
}

export function pullRequestChecks(root, title, base) {
  const phase = titlePhase(title)
  const { changed, added, renamedFrom } = diffOf(root, base)
  const shrinks = hasTable(root, base)
    ? addedAllowlistEntries(
        allowlistAt(root, base),
        allowlistAt(root, "HEAD"),
        renamedFrom,
      )
    : []
  if (phase) return { phase, failures: [...phaseChecks(root, phase, base), ...shrinks] }
  return {
    phase,
    failures: [
      ...untitledViolations(
        laneTable(root, base),
        changed.filter((path) => added.has(path)),
      ),
      ...shrinks,
    ],
  }
}

const option = (args, name) =>
  args.includes(name) ? (args[args.indexOf(name) + 1] ?? null) : undefined

async function main() {
  const root = join(dirname(fileURLToPath(import.meta.url)), "../..")
  const args = process.argv.slice(2)
  if (args[0] === "--write-outcomes") {
    const { writeFileSync } = await import("node:fs")
    writeFileSync(join(root, OUTCOME_PAGE), renderOutcomes(loadTable(root)))
    return 0
  }
  const base = option(args, "--base") ?? "HEAD^1"
  const phase = option(args, "--phase")
  const title = option(args, "--title")
  if (
    (phase === undefined) === (title === undefined) ||
    phase === null ||
    title === null
  ) {
    console.error(
      "usage: node scripts/architecture/phase-table.mjs --write-outcomes | --phase P2-n | --title <pull request title> [--base <git ref>, default HEAD^1]",
    )
    return 2
  }
  const result =
    phase !== undefined
      ? pullRequestChecks(root, `${phase}: `, base)
      : pullRequestChecks(root, title, base)
  const name = result.phase ? `phase ${result.phase}` : "piece-2 lane"
  if (result.failures.length) {
    console.error(`${name} check failed:\n`)
    for (const line of result.failures) console.error(`  ${line}`)
    return 1
  }
  console.log(`${name} check passed`)
  return 0
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href)
  process.exitCode = await main()
