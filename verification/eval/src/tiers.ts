import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { parseArgs } from "node:util"
import type { Capability, ProfileName } from "./api.ts"
import { evalRoot, registry } from "./capabilities.ts"
import { AREAS, type Area, isArea, isTier, TIERS, type Tier } from "./layout.ts"

export const ENGINES = ["chromium", "webkit"] as const

export type Engine = (typeof ENGINES)[number]

export function isEngine(name: unknown): name is Engine {
  return (ENGINES as readonly unknown[]).includes(name)
}

const KINDS = ["stories", "modelRuns"] as const

export type TierPlan = {
  readonly profile: ProfileName
  readonly requires: readonly Capability[]
  readonly only?: readonly (typeof KINDS)[number][]
  readonly engines?: readonly Engine[]
  readonly shards?: number
}

export type AreaPlan = {
  readonly area: Area
  readonly budgetMinutes: Readonly<Partial<Record<Tier, number>>>
  readonly checkMinutes: Readonly<Partial<Record<Tier, number>>>
  readonly tiers: Readonly<Partial<Record<Tier, TierPlan>>>
}

export type MatrixEntry = {
  readonly area: Area
  readonly tier: Tier
  readonly profile: ProfileName
  readonly requires: readonly Capability[]
  readonly only: readonly string[]
  readonly engine: string | null
  readonly shard: string
  readonly budgetMinutes: number
  readonly timeoutMinutes: number
}

export const EVAL_HEADROOM_MINUTES = 5

const PROFILES: readonly ProfileName[] = ["quiet", "default", "brutal"]

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

export function isCapability(name: unknown): name is Capability {
  return typeof name === "string" && Object.hasOwn(registry, name)
}

function requiredCapabilities(value: unknown, where: string): readonly Capability[] {
  if (value === undefined) return []
  if (!Array.isArray(value))
    throw new Error(`${where} requires must be a list of capabilities`)
  for (const name of value)
    if (!isCapability(name))
      throw new Error(`${where} requires ${String(name)}, which is not a capability`)
  if (new Set(value).size !== value.length)
    throw new Error(`${where} requires a capability twice`)
  return value
}

export function parseAreaPlan(text: string, source: string): AreaPlan {
  const value: unknown = JSON.parse(text)
  if (!isObject(value) || !isArea(value.area))
    throw new Error(`${source}: "area" must be one of ${AREAS.join(", ")}`)
  if (!isObject(value.tiers))
    throw new Error(`${source}: "tiers" must be an object naming each tier the area runs`)
  const tiers = value.tiers
  const budgets = isObject(value.budgetMinutes) ? value.budgetMinutes : {}
  const checks = isObject(value.checkMinutes) ? value.checkMinutes : {}
  const parsed: Partial<Record<Tier, TierPlan>> = {}
  for (const [name, plan] of Object.entries(tiers)) {
    if (!isTier(name)) throw new Error(`${source}: unknown tier ${name}`)
    if (!isObject(plan) || !PROFILES.includes(plan.profile as ProfileName))
      throw new Error(
        `${source}: tier ${name} needs a profile (quiet, default or brutal)`,
      )
    for (const key of Object.keys(plan))
      if (!["profile", "requires", "only", "engines", "shards"].includes(key))
        throw new Error(`${source}: tier ${name} has unknown field ${key}`)
    if (
      plan.only !== undefined &&
      (!Array.isArray(plan.only) ||
        !plan.only.every((kind) => (KINDS as readonly unknown[]).includes(kind)))
    )
      throw new Error(`${source}: tier ${name} only takes ${KINDS.join(", ")}`)
    if (
      plan.engines !== undefined &&
      (!Array.isArray(plan.engines) || !plan.engines.every(isEngine))
    )
      throw new Error(`${source}: tier ${name} engines take ${ENGINES.join(", ")}`)
    if (
      plan.shards !== undefined &&
      (!Number.isInteger(plan.shards) || (plan.shards as number) < 1)
    )
      throw new Error(`${source}: tier ${name} shards must be a whole number above 0`)
    parsed[name] = {
      ...(plan as Omit<TierPlan, "requires">),
      requires: requiredCapabilities(plan.requires, `${source}: tier ${name}`),
    }
  }
  for (const [name, minutes] of Object.entries(budgets))
    if (!isTier(name) || typeof minutes !== "number" || !(minutes > 0))
      throw new Error(`${source}: budgetMinutes.${name} must be a tier and a number`)
  for (const name of Object.keys(parsed))
    if (!Object.hasOwn(budgets, name))
      throw new Error(`${source}: tier ${name} needs budgetMinutes.${name}`)
  for (const [name, minutes] of Object.entries(checks))
    if (!isTier(name) || typeof minutes !== "number" || !(minutes > 0))
      throw new Error(`${source}: checkMinutes.${name} must be a tier and a number`)
  for (const name of Object.keys(parsed)) {
    if (!Object.hasOwn(checks, name))
      throw new Error(`${source}: tier ${name} needs checkMinutes.${name}`)
    if ((checks[name] as number) > (budgets[name] as number))
      throw new Error(
        `${source}: checkMinutes.${name} is longer than budgetMinutes.${name}`,
      )
  }
  return {
    area: value.area,
    budgetMinutes: budgets as AreaPlan["budgetMinutes"],
    checkMinutes: checks as AreaPlan["checkMinutes"],
    tiers: parsed,
  }
}

export function readAreaPlan(path: string): AreaPlan | undefined {
  if (!existsSync(path)) return undefined
  return parseAreaPlan(readFileSync(path, "utf8"), path)
}

export function areaPlans(root: string = evalRoot): readonly AreaPlan[] {
  return readdirSync(root, { withFileTypes: true })
    .filter((entry) => entry.isDirectory())
    .map((entry) => readAreaPlan(join(root, entry.name, "ci.json")))
    .filter((plan): plan is AreaPlan => plan !== undefined)
    .sort((left, right) => left.area.localeCompare(right.area))
}

export function matrix(
  plans: readonly AreaPlan[],
  tier: Tier,
): { readonly include: readonly MatrixEntry[] } {
  const include: MatrixEntry[] = []
  for (const plan of plans) {
    const chosen = plan.tiers[tier]
    if (!chosen) continue
    const shards = chosen.shards ?? 1
    const engines: readonly (string | null)[] = chosen.engines ?? [null]
    const budgetMinutes = plan.budgetMinutes[tier] as number
    for (const engine of engines)
      for (let index = 1; index <= shards; index += 1)
        include.push({
          area: plan.area,
          tier,
          profile: chosen.profile,
          requires: chosen.requires,
          only: chosen.only ?? [],
          engine,
          shard: `${index}/${shards}`,
          budgetMinutes,
          timeoutMinutes: budgetMinutes + EVAL_HEADROOM_MINUTES,
        })
  }
  return { include }
}

export function matrixOf(
  plans: readonly AreaPlan[],
  tiers: readonly Tier[],
): { readonly include: readonly MatrixEntry[] } {
  return { include: tiers.flatMap((tier) => matrix(plans, tier).include) }
}

if (import.meta.main) {
  const { values } = parseArgs({
    options: { tier: { type: "string", multiple: true } },
    strict: true,
  })
  const tiers = (values.tier ?? [])
    .flatMap((each) => each.split(/[\s,]+/))
    .filter(Boolean)
  if (tiers.length === 0 || !tiers.every(isTier)) {
    process.stderr.write(`--tier takes one or more of ${TIERS.join(", ")}\n`)
    process.exit(2)
  }
  process.stdout.write(`${JSON.stringify(matrixOf(areaPlans(), tiers))}\n`)
}
