export const EVAL_ROOT = "verification/eval"

export const AREAS = ["turns", "enterprise", "issues", "desktop"] as const

export type Area = (typeof AREAS)[number]

export const AREA_PHASE = {
  turns: "A1",
  enterprise: "A2",
  issues: "A3",
  desktop: "A4",
} as const satisfies Readonly<Record<Area, string>>

export const FINAL_PHASE = "final"

export const ENGINE_PHASES = ["E0", "E2a", "E2b", "E3", "E4"] as const

export const FEATURE_PHASES = [
  "artifacts-A",
  "artifacts-B",
  "artifacts-C",
  "artifacts-D",
  "library-3a",
  "enterprise-E1",
  "enterprise-E2",
  "enterprise-E8",
] as const

export type Phase = (typeof ENGINE_PHASES)[number] | (typeof FEATURE_PHASES)[number]

export const TIERS = ["pr", "merge", "full", "chaos", "nightly", "perf"] as const

export type Tier = (typeof TIERS)[number]

export const CORE = "core"

export const CENSUS_OLD_PLACES = `${EVAL_ROOT}/census/old-places.json`

export function areaOldPlaces(area: Area): string {
  return `${EVAL_ROOT}/${area}/old-places.json`
}

export const CLOCK_CLEAN = `${EVAL_ROOT}/clock-clean`

export function isArea(name: unknown): name is Area {
  return (AREAS as readonly unknown[]).includes(name)
}

export function isTier(name: unknown): name is Tier {
  return (TIERS as readonly unknown[]).includes(name)
}
