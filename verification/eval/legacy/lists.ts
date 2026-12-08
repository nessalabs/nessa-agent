import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"

export const LEGACY_AREAS = ["turns", "enterprise", "issues", "desktop"] as const

export type LegacyArea = (typeof LEGACY_AREAS)[number]

export const CHAOS_RUNNERS = {
  conversation: {
    path: "verification/desktop/scripts/conversation-chaos.mjs",
    writesReport: false,
  },
  enterprise: {
    path: "verification/desktop/scripts/enterprise-chaos.mjs",
    writesReport: true,
  },
} as const

export type ChaosRunner = keyof typeof CHAOS_RUNNERS

export type LegacyList = {
  readonly area: LegacyArea
  readonly stress: readonly string[]
  readonly stressArgs: Readonly<Record<string, readonly string[]>>
  readonly pair: readonly string[]
  readonly checks: readonly string[]
  readonly chaos: readonly ChaosRunner[]
  readonly nested: readonly string[]
  readonly placeholders: readonly string[]
}

const LIST_FIELDS = [
  "stress",
  "pair",
  "checks",
  "chaos",
  "nested",
  "placeholders",
] as const

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function strings(value: unknown, where: string): readonly string[] {
  if (value === undefined) return []
  if (
    !Array.isArray(value) ||
    value.some((each) => typeof each !== "string" || each === "")
  )
    throw new Error(`${where} must be a list of names`)
  const seen = new Set<string>()
  for (const each of value as string[]) {
    if (seen.has(each)) throw new Error(`${where} names ${each} twice`)
    seen.add(each)
  }
  return value as string[]
}

export function parseLegacyList(text: string, source: string): LegacyList {
  const value: unknown = JSON.parse(text)
  if (!isObject(value) || !LEGACY_AREAS.includes(value.area as LegacyArea))
    throw new Error(`${source}: "area" must be one of ${LEGACY_AREAS.join(", ")}`)
  for (const key of Object.keys(value))
    if (
      key !== "area" &&
      key !== "stressArgs" &&
      !(LIST_FIELDS as readonly string[]).includes(key)
    )
      throw new Error(`${source}: unknown field ${key}`)
  const lists = Object.fromEntries(
    LIST_FIELDS.map((field) => [field, strings(value[field], `${source}: ${field}`)]),
  )
  for (const runner of lists.chaos)
    if (!Object.hasOwn(CHAOS_RUNNERS, runner))
      throw new Error(
        `${source}: chaos names ${runner}, not one of ${Object.keys(CHAOS_RUNNERS).join(", ")}`,
      )
  const stressArgs: Record<string, readonly string[]> = {}
  const rawArgs = value.stressArgs ?? {}
  if (!isObject(rawArgs))
    throw new Error(`${source}: stressArgs must map a stress kind to its arguments`)
  for (const [kind, args] of Object.entries(rawArgs)) {
    if (!lists.stress.includes(kind))
      throw new Error(`${source}: stressArgs names ${kind}, which stress does not list`)
    stressArgs[kind] = strings(args, `${source}: stressArgs.${kind}`)
  }
  return {
    area: value.area as LegacyArea,
    stress: lists.stress,
    stressArgs,
    pair: lists.pair,
    checks: lists.checks,
    chaos: lists.chaos as readonly ChaosRunner[],
    nested: lists.nested,
    placeholders: lists.placeholders,
  }
}

export function readLegacyLists(evalRoot: string): readonly LegacyList[] {
  const lists: LegacyList[] = []
  for (const area of LEGACY_AREAS) {
    const path = join(evalRoot, area, "legacy.json")
    if (!existsSync(path)) continue
    const list = parseLegacyList(readFileSync(path, "utf8"), path)
    if (list.area !== area)
      throw new Error(`${path}: names area ${list.area}, not ${area}`)
    lists.push(list)
  }
  const owner = new Map<string, string>()
  for (const list of lists)
    for (const field of LIST_FIELDS)
      for (const name of list[field]) {
        const key = `${field === "checks" || field === "chaos" ? field : "step"}:${name}`
        const other = owner.get(key)
        if (other !== undefined)
          throw new Error(`${name} is in both ${other} and ${list.area}/legacy.json`)
        owner.set(key, `${list.area}/legacy.json`)
      }
  return lists
}

export function isEmpty(list: LegacyList): boolean {
  return LIST_FIELDS.every((field) => list[field].length === 0)
}
