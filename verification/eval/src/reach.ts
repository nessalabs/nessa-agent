import { readFileSync } from "node:fs"
import { join } from "node:path"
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

export function reachedCrates(
  changed: readonly string[],
  graph: CrateGraph,
): ReadonlyMap<string, string> {
  const reached = new Map<string, string>()
  const queue: string[] = []
  for (const file of changed) {
    const member = graph.members.find((each) => file.startsWith(`${each.dir}/`))
    if (!member || reached.has(member.name)) continue
    reached.set(member.name, file)
    queue.push(member.name)
  }
  while (queue.length > 0) {
    const name = queue.pop() as string
    for (const dependent of graph.dependents.get(name) ?? []) {
      if (reached.has(dependent)) continue
      reached.set(dependent, reached.get(name) as string)
      queue.push(dependent)
    }
  }
  return reached
}

function wholeBuild(file: string, graph: CrateGraph): boolean {
  return (
    WHOLE_BUILD.has(file) ||
    graph.members.some((each) => file === `${each.dir}/Cargo.toml`)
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
  for (const file of changed) {
    if (wholeBuild(file, graph)) {
      for (const area of AREAS) choose(area, `${file} changes every crate's build`)
      continue
    }
    if (!file.startsWith(`${EVAL_ROOT}/`)) continue
    const folder = file.slice(EVAL_ROOT.length + 1).split("/")[0]
    if (isArea(folder)) choose(folder, `${file} is in the area's folder`)
    else for (const area of AREAS) choose(area, `${file} is in the suite's core`)
  }
  const crates = reachedCrates(changed, graph)
  for (const reach of reaches) {
    for (const crate of reach.crates) {
      const file = crates.get(crate)
      if (file !== undefined) choose(reach.area, `${file} reaches ${crate}`)
    }
    for (const file of changed)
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
