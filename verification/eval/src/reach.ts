import { readFileSync } from "node:fs"
import { join } from "node:path"
import { inertPath } from "../../../scripts/documentation-only.mjs"
import type { ProcessPort } from "./process.ts"
import { AREAS, type Area, EVAL_ROOT, isArea } from "./layout.ts"

export type AreaReach = {
  readonly area: Area
  readonly crates: readonly string[]
  readonly paths: readonly string[]
}

export type CrateGraph = {
  readonly members: readonly { readonly name: string; readonly dir: string }[]
  readonly dependents: ReadonlyMap<string, ReadonlySet<string>>
}

export const NOT_CHANGED = "area not changed"

const WHOLE_BUILD = new Set(["Cargo.lock", "Cargo.toml", "rust-toolchain.toml"])

export const NOTHING: readonly string[] = ["design/", "docs/reviews/"]

export function reachesNothing(file: string): boolean {
  return inertPath(file) || NOTHING.some((folder) => file.startsWith(folder))
}

function strings(value: unknown, where: string): readonly string[] {
  if (!Array.isArray(value) || value.some((each) => typeof each !== "string" || !each))
    throw new Error(`${where} must be a list of names`)
  return value as string[]
}

export function pathPrefix(pattern: string): string {
  const prefix = pattern.endsWith("/**") ? pattern.slice(0, -2) : pattern
  if (prefix.includes("*"))
    throw new Error(`${pattern}: a reach path is a file, a folder, or a folder/**`)
  return prefix
}

export function parseReach(text: string, source: string): AreaReach {
  const value: unknown = JSON.parse(text)
  if (typeof value !== "object" || value === null || Array.isArray(value))
    throw new Error(`${source}: must be an object`)
  const record = value as Record<string, unknown>
  if (!isArea(record.area))
    throw new Error(`${source}: "area" must be one of ${AREAS.join(", ")}`)
  for (const key of Object.keys(record))
    if (key !== "area" && key !== "crates" && key !== "paths")
      throw new Error(`${source}: unknown field ${key}`)
  const paths = strings(record.paths, `${source}: paths`)
  for (const path of paths) pathPrefix(path)
  return { area: record.area, crates: strings(record.crates, `${source}: crates`), paths }
}

export function readReaches(root: string): readonly AreaReach[] {
  return AREAS.map((area) => {
    const path = join(root, area, "reach.json")
    const reach = parseReach(readFileSync(path, "utf8"), path)
    if (reach.area !== area) throw new Error(`${path}: names area ${reach.area}`)
    return reach
  })
}

function matches(file: string, pattern: string): boolean {
  const prefix = pathPrefix(pattern)
  return prefix.endsWith("/") ? file.startsWith(prefix) : file === prefix
}

function closure(start: string, graph: CrateGraph): readonly string[] {
  const seen = new Set([start])
  const queue = [start]
  while (queue.length > 0) {
    const name = queue.pop() as string
    for (const dependent of graph.dependents.get(name) ?? []) {
      if (seen.has(dependent)) continue
      seen.add(dependent)
      queue.push(dependent)
    }
  }
  return [...seen]
}

function changedMembers(
  changed: readonly string[],
  graph: CrateGraph,
): ReadonlyMap<string, string> {
  const members = new Map<string, string>()
  for (const file of changed) {
    const member = graph.members.find((each) => file.startsWith(`${each.dir}/`))
    if (member && !members.has(member.name)) members.set(member.name, file)
  }
  return members
}

export function reachedCrates(
  changed: readonly string[],
  graph: CrateGraph,
): ReadonlyMap<string, string> {
  const reached = new Map<string, string>()
  for (const [name, file] of changedMembers(changed, graph))
    for (const crate of closure(name, graph))
      if (!reached.has(crate)) reached.set(crate, file)
  return reached
}

function listsCrate(reach: AreaReach, crate: string, graph: CrateGraph): boolean {
  const dir = graph.members.find((each) => each.name === crate)?.dir
  return (
    reach.crates.includes(crate) ||
    (dir !== undefined && reach.paths.some((pattern) => matches(`${dir}/`, pattern)))
  )
}

function wholeBuild(file: string, graph: CrateGraph): boolean {
  return (
    WHOLE_BUILD.has(file) ||
    graph.members.some((each) => file === `${each.dir}/Cargo.toml`)
  )
}

function unlistedEnd(
  crates: readonly string[],
  reaches: readonly AreaReach[],
  graph: CrateGraph,
): string | undefined {
  return crates.find(
    (crate) =>
      (graph.dependents.get(crate)?.size ?? 0) === 0 &&
      !reaches.some((reach) => listsCrate(reach, crate, graph)),
  )
}

function recognised(
  file: string,
  reaches: readonly AreaReach[],
  graph: CrateGraph,
): boolean {
  return (
    file.startsWith(`${EVAL_ROOT}/`) ||
    graph.members.some((each) => file.startsWith(`${each.dir}/`)) ||
    reaches.some((reach) => reach.paths.some((pattern) => matches(file, pattern)))
  )
}

export function selectAreas(
  reaches: readonly AreaReach[],
  changed: readonly string[],
  graph: CrateGraph,
): ReadonlyMap<Area, string> {
  const selected = new Map<Area, string>()
  const choose = (area: Area, why: string) => {
    if (!selected.has(area)) selected.set(area, why)
  }
  const chooseAll = (why: string) => {
    for (const area of AREAS) choose(area, why)
  }
  const read = changed.filter((file) => !reachesNothing(file))
  for (const file of read) {
    if (wholeBuild(file, graph)) {
      chooseAll(`${file} changes every crate's build`)
      continue
    }
    if (!recognised(file, reaches, graph)) {
      chooseAll(`${file} is in no crate, area path or area folder`)
      continue
    }
    if (!file.startsWith(`${EVAL_ROOT}/`)) continue
    const folder = file.slice(EVAL_ROOT.length + 1).split("/")[0]
    if (isArea(folder)) choose(folder, `${file} is in the area's folder`)
    else chooseAll(`${file} is in the suite's core`)
  }
  for (const [name, file] of changedMembers(read, graph)) {
    const crate = unlistedEnd(closure(name, graph), reaches, graph)
    if (crate === undefined) continue
    chooseAll(
      crate === name
        ? `${file} is in ${name}, which no reach.json lists`
        : `${file} is in ${name}, which ${crate} uses, and no reach.json lists ${crate}`,
    )
  }
  const crates = reachedCrates(read, graph)
  for (const reach of reaches) {
    for (const [crate, file] of crates)
      if (listsCrate(reach, crate, graph)) choose(reach.area, `${file} reaches ${crate}`)
    for (const file of read)
      if (reach.paths.some((pattern) => matches(file, pattern)))
        choose(reach.area, `${file} is in the area's paths`)
  }
  return selected
}

export function changedFiles(
  processes: ProcessPort,
  options: {
    readonly ref: string
    readonly root: string
    readonly env: Readonly<Record<string, string>>
    readonly tag: string
  },
): readonly string[] {
  const result = processes.run(
    "git",
    ["-C", options.root, "diff", "--name-only", "--no-renames", options.ref],
    options.env,
    options.tag,
  )
  if (result.status !== 0)
    throw new Error(
      `git diff against ${options.ref} exited ${result.status}: ${result.stderr.trim()}`,
    )
  return result.stdout
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
}
