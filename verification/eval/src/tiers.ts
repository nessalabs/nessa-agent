import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { parseArgs } from "node:util"
import type { ProfileName, Tier } from "./api.ts"
import { evalRoot } from "./capabilities.ts"

export type TierPlan = {
  readonly profile: ProfileName
  readonly only?: readonly ("stories" | "modelRuns")[]
  readonly engines?: readonly ("chromium" | "webkit")[]
  readonly shards?: number
}

export type AreaPlan = {
  readonly area: string
  readonly budgetMinutes: Readonly<Partial<Record<Tier, number>>>
  readonly tiers: Readonly<Partial<Record<Tier, TierPlan>>>
}

export type MatrixEntry = {
  readonly area: string
  readonly tier: Tier
  readonly profile: ProfileName
  readonly only: readonly string[]
  readonly engine: string | null
  readonly shard: string
  readonly budgetMinutes: number | null
}

const TIERS: readonly Tier[] = ["pr", "merge", "full", "chaos", "nightly", "perf"]
const PROFILES: readonly ProfileName[] = ["quiet", "default", "brutal"]

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

export function parseAreaPlan(text: string, source: string): AreaPlan {
  const value: unknown = JSON.parse(text)
  if (!isObject(value) || typeof value.area !== "string")
    throw new Error(`${source}: needs an "area" name`)
  const tiers = isObject(value.tiers) ? value.tiers : {}
  const budgets = isObject(value.budgetMinutes) ? value.budgetMinutes : {}
  const parsed: Partial<Record<Tier, TierPlan>> = {}
  for (const [name, plan] of Object.entries(tiers)) {
    if (!TIERS.includes(name as Tier)) throw new Error(`${source}: unknown tier ${name}`)
    if (!isObject(plan) || !PROFILES.includes(plan.profile as ProfileName))
      throw new Error(
        `${source}: tier ${name} needs a profile (quiet, default or brutal)`,
      )
    parsed[name as Tier] = plan as TierPlan
  }
  for (const [name, minutes] of Object.entries(budgets))
    if (!TIERS.includes(name as Tier) || typeof minutes !== "number")
      throw new Error(`${source}: budgetMinutes.${name} must be a tier and a number`)
  return {
    area: value.area,
    budgetMinutes: budgets as AreaPlan["budgetMinutes"],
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
    for (const engine of engines)
      for (let index = 1; index <= shards; index += 1)
        include.push({
          area: plan.area,
          tier,
          profile: chosen.profile,
          only: chosen.only ?? [],
          engine,
          shard: `${index}/${shards}`,
          budgetMinutes: plan.budgetMinutes[tier] ?? null,
        })
  }
  return { include }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { tier: { type: "string" } }, strict: true })
  if (!values.tier || !TIERS.includes(values.tier as Tier)) {
    process.stderr.write(`--tier takes one of ${TIERS.join(", ")}\n`)
    process.exit(2)
  }
  process.stdout.write(`${JSON.stringify(matrix(areaPlans(), values.tier as Tier))}\n`)
}
