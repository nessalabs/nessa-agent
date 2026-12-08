import { existsSync, readFileSync } from "node:fs"
import type { Area, CheckResult, RuleId, Tier } from "./api.ts"
import { RULE_ID, SCENARIO } from "./junit.ts"
import { AREAS, isArea, isTier, TIERS } from "./layout.ts"

export type ReplacingCase = {
  readonly rule: RuleId
  readonly scenario: string
  readonly tier: Tier
}

export type Replacement = {
  readonly path: string
  readonly cases: readonly ReplacingCase[]
}

export type ReplacedList = {
  readonly area: Area
  readonly replaced: readonly Replacement[]
}

export type CaseResult = {
  readonly rule: string
  readonly scenario: string
  readonly result: CheckResult
}

export type ReplacementFailure = {
  readonly path: string
  readonly rule: RuleId
  readonly scenario: string
  readonly message: string
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function onlyFields(
  value: Record<string, unknown>,
  fields: readonly string[],
  where: string,
): void {
  for (const key of Object.keys(value))
    if (!fields.includes(key)) throw new Error(`${where} has unknown field ${key}`)
}

function parseCase(value: unknown, where: string): ReplacingCase {
  if (!isObject(value)) throw new Error(`${where} must be an object`)
  onlyFields(value, ["rule", "scenario", "tier"], where)
  if (typeof value.rule !== "string" || !RULE_ID.test(value.rule))
    throw new Error(`${where} rule must be a rule ID`)
  if (typeof value.scenario !== "string" || !SCENARIO.test(value.scenario))
    throw new Error(`${where} scenario must be a kebab-case scenario name`)
  if (!isTier(value.tier))
    throw new Error(`${where} tier must be one of ${TIERS.join(", ")}`)
  return { rule: value.rule as RuleId, scenario: value.scenario, tier: value.tier }
}

function parseReplacement(value: unknown, where: string): Replacement {
  if (!isObject(value)) throw new Error(`${where} must be an object`)
  onlyFields(value, ["path", "cases"], where)
  if (typeof value.path !== "string" || value.path.trim() === "")
    throw new Error(`${where} path must name the old place it replaces`)
  if (!Array.isArray(value.cases) || value.cases.length === 0)
    throw new Error(
      `${where} (${value.path}) must name at least one case that replaces it`,
    )
  const cases = value.cases.map((entry, index) =>
    parseCase(entry, `${where}.cases[${index}]`),
  )
  const keys = new Set(
    cases.map((entry) => `${entry.rule}|${entry.scenario}|${entry.tier}`),
  )
  if (keys.size !== cases.length)
    throw new Error(`${where} (${value.path}) names a case twice`)
  return { path: value.path, cases }
}

export function parseReplaced(text: string, source: string): ReplacedList {
  const value: unknown = JSON.parse(text)
  if (!isObject(value)) throw new Error(`${source}: must be an object`)
  onlyFields(value, ["area", "replaced"], source)
  if (!isArea(value.area))
    throw new Error(`${source}: "area" must be one of ${AREAS.join(", ")}`)
  if (!Array.isArray(value.replaced))
    throw new Error(`${source}: "replaced" must be a list`)
  const replaced = value.replaced.map((entry, index) =>
    parseReplacement(entry, `${source}: replaced[${index}]`),
  )
  const paths = new Set(replaced.map((entry) => entry.path))
  if (paths.size !== replaced.length)
    throw new Error(`${source}: an old place is listed twice`)
  return { area: value.area, replaced }
}

export function readReplaced(path: string): ReplacedList | undefined {
  if (!existsSync(path)) return undefined
  return parseReplaced(readFileSync(path, "utf8"), path)
}

function unreached(result: CheckResult | undefined): string | undefined {
  if (result === undefined) return "no check produced it"
  if (result.status === "notReached")
    return `not reached: ${result.reason ?? result.missing.join(", ")}`
  if (result.status === "unknown") return `unknown: ${result.reason}`
  return undefined
}

export function replacementFailures(
  replaced: readonly Replacement[],
  results: readonly CaseResult[],
  tier: Tier,
): readonly ReplacementFailure[] {
  const byCase = new Map<string, CheckResult>()
  for (const entry of results) {
    const key = `${entry.rule}|${entry.scenario}`
    const kept = byCase.get(key)
    if (kept === undefined || unreached(kept) !== undefined) byCase.set(key, entry.result)
  }
  const failures: ReplacementFailure[] = []
  for (const replacement of replaced)
    for (const entry of replacement.cases) {
      if (entry.tier !== tier) continue
      const why = unreached(byCase.get(`${entry.rule}|${entry.scenario}`))
      if (why === undefined) continue
      failures.push({
        path: replacement.path,
        rule: entry.rule,
        scenario: entry.scenario,
        message: `replaces ${replacement.path}: ${entry.rule}|${entry.scenario} was not reached (${why})`,
      })
    }
  return failures
}
