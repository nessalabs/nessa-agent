import { existsSync, readFileSync } from "node:fs"
import { join } from "node:path"
import {
  AREAS,
  type Area,
  areaLegacyList,
  CHAOS_RUNNERS,
  type ChaosRunner,
  EVAL_ROOT,
  isArea,
  LEGACY_FIELDS,
  RUN_ALL_DIR,
  STEP_FIELDS,
} from "../src/layout.ts"

export type LegacyList = {
  readonly area: Area
  readonly stress: readonly string[]
  readonly stressArgs: Readonly<Record<string, readonly string[]>>
  readonly pair: readonly string[]
  readonly checks: readonly string[]
  readonly runAll: Readonly<Record<string, number>>
  readonly chaos: readonly ChaosRunner[]
  readonly chaosActions: readonly string[]
  readonly nested: readonly string[]
  readonly placeholders: readonly string[]
}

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
  if (!isObject(value) || !isArea(value.area))
    throw new Error(`${source}: "area" must be one of ${AREAS.join(", ")}`)
  for (const key of Object.keys(value))
    if (
      key !== "area" &&
      key !== "stressArgs" &&
      key !== "runAll" &&
      !(LEGACY_FIELDS as readonly string[]).includes(key)
    )
      throw new Error(`${source}: unknown field ${key}`)
  const lists = Object.fromEntries(
    LEGACY_FIELDS.map((field) => [field, strings(value[field], `${source}: ${field}`)]),
  )
  for (const runner of lists.chaos)
    if (!Object.hasOwn(CHAOS_RUNNERS, runner))
      throw new Error(
        `${source}: chaos names ${runner}, not one of ${Object.keys(CHAOS_RUNNERS).join(", ")}`,
      )
  if (lists.chaosActions.length > 0 && !lists.chaos.includes("enterprise"))
    throw new Error(
      `${source}: chaosActions are run by the enterprise chaos runner, which chaos does not list`,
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
  const runAll: Record<string, number> = {}
  const rawRunAll = value.runAll ?? {}
  if (!isObject(rawRunAll))
    throw new Error(`${source}: runAll must map a check to its place in run-all`)
  for (const [check, position] of Object.entries(rawRunAll)) {
    if (!lists.checks.includes(check))
      throw new Error(`${source}: runAll names ${check}, which checks does not list`)
    if (runAllName(check) === undefined)
      throw new Error(
        `${source}: runAll names ${check}, which is not a check in ${RUN_ALL_DIR}`,
      )
    if (typeof position !== "number" || !Number.isInteger(position) || position < 1)
      throw new Error(`${source}: runAll.${check} must be a whole number from 1`)
    runAll[check] = position
  }
  return {
    area: value.area,
    stress: lists.stress,
    stressArgs,
    pair: lists.pair,
    checks: lists.checks,
    runAll,
    chaos: lists.chaos as readonly ChaosRunner[],
    chaosActions: lists.chaosActions,
    nested: lists.nested,
    placeholders: lists.placeholders,
  }
}

export function runAllName(check: string): string | undefined {
  const name = check.startsWith(`${RUN_ALL_DIR}/`)
    ? check.slice(RUN_ALL_DIR.length + 1)
    : undefined
  return name !== undefined && /^[\w-]+\.mjs$/.test(name) ? name.slice(0, -4) : undefined
}

export function runAllChecks(lists: readonly LegacyList[]): readonly string[] {
  const placed = new Map<number, string>()
  for (const list of lists)
    for (const [check, position] of Object.entries(list.runAll)) {
      const other = placed.get(position)
      if (other !== undefined)
        throw new Error(`runAll places ${check} and ${other} both at ${position}`)
      placed.set(position, check)
    }
  return [...placed]
    .sort(([left], [right]) => left - right)
    .map(([, check]) => runAllName(check) as string)
}

export function readLegacyLists(evalRoot: string): readonly LegacyList[] {
  const lists: LegacyList[] = []
  for (const area of AREAS) {
    const path = join(evalRoot, areaLegacyList(area).slice(EVAL_ROOT.length + 1))
    if (!existsSync(path)) continue
    const list = parseLegacyList(readFileSync(path, "utf8"), path)
    if (list.area !== area)
      throw new Error(`${path}: names area ${list.area}, not ${area}`)
    lists.push(list)
  }
  const owner = new Map<string, string>()
  for (const list of lists)
    for (const field of LEGACY_FIELDS)
      for (const name of list[field]) {
        const key = `${(STEP_FIELDS as readonly string[]).includes(field) ? "step" : field}:${name}`
        const other = owner.get(key)
        if (other !== undefined)
          throw new Error(`${name} is in both ${other} and ${list.area}/legacy.json`)
        owner.set(key, `${list.area}/legacy.json`)
      }
  return lists
}
