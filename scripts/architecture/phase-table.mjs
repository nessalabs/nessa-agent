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
    for (const entry of [...row.owns, ...row.creates])
      for (const outer of claims(table, entry).filter(
        (claim) => claim.entry !== entry && claim.phase !== phase,
      ))
        if (
          !consumedBy(table, phase).has(outer.phase) &&
          !consumedBy(table, outer.phase).has(phase)
        )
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

export const OUTCOME_DIR = "docs/design/logical-gateway/outcomes"
export const ALLOWLIST_DIR = "docs/design/logical-gateway/allowlist"
export const TABLE = "docs/design/logical-gateway/phases.json"

export function wiringPath(path, present = () => false) {
  if (/^crates\/[^/]+\/Cargo\.toml$/.test(path)) return true
  if (/^crates\/[^/]+\/src\/(?:.+\/)?(?:mod|lib|main)\.rs$/.test(path)) return true
  return /^crates\/.+\.rs$/.test(path) && present(`${path.slice(0, -3)}/`)
}

export const crateTestPath = (path) => /^crates\/[^/]+\/tests\//.test(path)

const siteLine = (line) => /^\s*"crates\/[^"]+",?\s*$/.test(line)

export function siteOnlyEdit(patch) {
  if (patch === null || patch === undefined) return false
  const { removed, added } = patchLines(patch)
  return removed.length + added.length > 0 && [...removed, ...added].every(siteLine)
}

export function laneViolations(table, phase, changed, context = {}) {
  const row = table.phases[phase]
  if (!row) return [`unknown phase ${phase}`]
  const added = context.added ?? new Set()
  const patches = context.patches ?? new Map()
  const present = context.present ?? (() => false)
  const failures = []
  for (const path of changed) {
    if (table.ledgers.includes(path)) continue
    if (table.generated?.includes(path)) continue
    const owner = ownerOf(table, path)
    if (owner === phase) continue
    if (row.stubs.includes(path)) {
      if (added.has(path)) continue
      failures.push(`${path}: ${phase} may create this stub for ${owner}, not edit it`)
      continue
    }
    if (wiringPath(path, present) || crateTestPath(path)) continue
    if (path.startsWith(`${OUTCOME_DIR}/`) && siteOnlyEdit(patches.get(path))) continue
    failures.push(
      `${path}: ${owner ? `owned by ${owner}` : "owned by no phase"}, not ${phase}`,
    )
  }
  return failures
}

export function appendOnlyPaths(table, phase, changed, present = () => false) {
  return changed.filter(
    (path) =>
      table.ledgers.includes(path) ||
      (wiringPath(path, present) && ownerOf(table, path) !== phase),
  )
}

export function phaseData(table, path) {
  if (path === TABLE) return "P2-0"
  if (path.startsWith(`${OUTCOME_DIR}/`) || path.startsWith(`${ALLOWLIST_DIR}/`))
    return ownerOf(table, path) ?? "P2-0"
  for (const [phase, row] of Object.entries(table.phases))
    if (row.repository === HOME && row.creates.some((entry) => covers(entry, path)))
      return ownerOf(table, path)
  return null
}

export function titlePhase(title) {
  return /(?:^|[^A-Za-z0-9])(P2-[0-6H])(?:[^A-Za-z0-9]|$)/.exec(title ?? "")?.[1] ?? null
}

export function untitledViolations(table, changed) {
  const named = new Set(changed.map((path) => phaseData(table, path)).filter(Boolean))
  return [...named].map(
    (phase) =>
      `this pull request changes files only ${phase} creates or phase-table data; name the phase in its title, such as "${phase}: ..."`,
  )
}

export function patchLines(patch) {
  const removed = []
  const added = []
  let inHunk = false
  for (const line of patch.split("\n")) {
    if (line.startsWith("diff --git ")) inHunk = false
    else if (line.startsWith("@@")) inHunk = true
    else if (!inHunk || line.startsWith("\\")) continue
    else if (line.startsWith("-")) removed.push(line.slice(1))
    else if (line.startsWith("+")) added.push(line.slice(1))
  }
  return { removed, added }
}

const withoutComma = (line) => line.trimEnd().replace(/,$/, "")

function listTokens(line) {
  const text = withoutComma(line)
  if (!/[,[\]]/.test(text)) return null
  return text
    .replace(/([[\]])/g, ",$1,")
    .split(",")
    .map((item) => item.trim())
    .filter(Boolean)
}

function inlineListGrows(before, after) {
  const old = listTokens(before)
  const next = listTokens(after)
  if (!old || !next) return false
  let index = 0
  for (const item of next) {
    if (item === old[index]) index += 1
    else if (item === "[" || item === "]") return false
  }
  return index === old.length
}

const memberPattern = /["'](crates\/[^"']+)["']/g
const members = (lines) =>
  new Set(lines.flatMap((line) => [...line.matchAll(memberPattern)].map((m) => m[1])))

export function ledgerViolations(table, phase, patches, appendOnly = table.ledgers) {
  const failures = []
  for (const [path, patch] of patches) {
    if (!appendOnly.includes(path)) continue
    if (patch === null) {
      failures.push(`${path}: a ledger file is append-only; its diff could not be read`)
      continue
    }
    const { removed, added } = patchLines(patch)
    const free = added.map(() => true)
    const take = (line, same) => {
      const index = added.findIndex((next, at) => free[at] && same(line, next))
      if (index < 0) return false
      free[index] = false
      return true
    }
    const left = removed.filter((line) => !take(line, (a, b) => a === b))
    for (const line of left)
      if (
        !take(line, (a, b) => withoutComma(a) === withoutComma(b)) &&
        !take(line, inlineListGrows)
      )
        failures.push(
          `${path}: an append-only file only grows; "${line.trim()}" was removed or changed`,
        )
    if (path !== "Cargo.toml") continue
    const before = members(removed)
    for (const member of members(added))
      if (!before.has(member) && ownerOf(table, `${member}/Cargo.toml`) !== phase)
        failures.push(
          `Cargo.toml: ${phase} adds workspace member ${member}, a crate it does not own`,
        )
  }
  return failures
}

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
  store: [
    /\bnessa_local_database::open\w*\b/,
    /\bopen_encrypted\b/,
    /\buse\s+(?:::)?nessa_local_database::\{[^}]*\bopen\w*\b/,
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
    "Generated from the phase files in [outcomes/](outcomes/) by `node scripts/architecture/phase-table.mjs --write-outcomes`; edit the JSON, not this file. Each phase adds and edits rows only in its own file. Every durable store, process-local authority and boot loop of the gateway, each with its outcome under [ADR 1705](../../adr/todo/1705-logical-gateway-per-organization.md). `pnpm architecture` refuses a store, boot loop or process-local map in the code that has no row here.",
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
  ]
  const page = join(root, OUTCOME_PAGE)
  if (!existsSync(page) || readFileSync(page, "utf8") !== renderOutcomes(table))
    failures.push(
      `${OUTCOME_PAGE}: out of date; run node scripts/architecture/phase-table.mjs --write-outcomes`,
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

export function changedFiles(nameStatus) {
  const files = []
  for (const line of nameStatus.split("\n")) {
    if (!line.trim()) continue
    const [status, ...paths] = line.split("\t")
    files.push({ status: status[0], paths: paths.map(normalizedPath) })
  }
  return files
}

const git = (root, args) =>
  execFileSync("git", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 })

function diffOf(root, base) {
  const files = changedFiles(git(root, ["diff", "--name-status", "-M", base, "HEAD"]))
  return {
    changed: files.flatMap((file) => file.paths),
    added: new Set(
      files.filter((file) => file.status === "A").map((file) => file.paths[0]),
    ),
  }
}

const shownAt = (root, ref, path) => {
  try {
    return git(root, ["show", `${ref}:${path}`])
  } catch {
    return "[]"
  }
}

export function phaseChecks(root, phase, base) {
  const { table, failures } = treeChecks(root)
  const { changed, added } = diffOf(root, base)
  const present = (entry) => existsSync(join(root, entry))
  const appendOnly = appendOnlyPaths(table, phase, changed, present)
  const patches = new Map(
    changed
      .filter(
        (path) =>
          appendOnly.includes(path) ||
          (path.startsWith(`${OUTCOME_DIR}/`) && ownerOf(table, path) !== phase),
      )
      .filter((path) => present(path) || !added.has(path))
      .map((path) => [
        path,
        git(root, ["diff", "--unified=0", base, "HEAD", "--", path]),
      ]),
  )
  const shrinks = changed
    .filter(
      (path) => path.startsWith(`${ALLOWLIST_DIR}/`) && present(path) && !added.has(path),
    )
    .flatMap((path) =>
      addedAllowlistEntries(
        JSON.parse(shownAt(root, base, path)),
        JSON.parse(readFileSync(join(root, path), "utf8")),
      ),
    )
  const packages = cratePackages(root)
  const onMain = new Set(
    packages.map((pkg) => pkg.dir).filter((dir) => !added.has(`${dir}/Cargo.toml`)),
  )
  return [
    ...failures,
    ...laneViolations(table, phase, changed, { added, patches, present }),
    ...ledgerViolations(table, phase, [...patches], appendOnly),
    ...shrinks,
    ...dependencyViolations(table, phase, packages, onMain),
    ...stressViolations(table, phase, (step) => stepExists(root, step)),
  ]
}

export function pullRequestChecks(root, title, base) {
  const phase = titlePhase(title)
  if (phase) return { phase, failures: phaseChecks(root, phase, base) }
  const { changed } = diffOf(root, base)
  return { phase, failures: untitledViolations(loadTable(root), changed) }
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
      ? { phase, failures: phaseChecks(root, phase, base) }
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
