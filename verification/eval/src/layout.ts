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

export type AreaPhase = (typeof AREA_PHASE)[Area] | typeof FINAL_PHASE

export const PHASES: readonly AreaPhase[] = [
  ...AREAS.map((area) => AREA_PHASE[area]),
  FINAL_PHASE,
]

export const ENGINE_PHASES = ["E0", "E2a", "E2b", "E3", "E4", "S1"] as const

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

export function areaLegacyList(area: Area): string {
  return `${EVAL_ROOT}/${area}/legacy.json`
}

export const LEGACY_BRIDGE = `${EVAL_ROOT}/legacy`

export const LEGACY_JUNIT = `${LEGACY_BRIDGE}/stress-junit.mjs`

export const CLOCK_CLEAN = `${EVAL_ROOT}/clock-clean`

export function bridgePresent(
  root: string,
  exists: (path: string) => boolean,
  readdir: (path: string) => readonly string[],
): boolean {
  const bridge = `${root}/${LEGACY_BRIDGE}`
  return exists(bridge) && readdir(bridge).length > 0
}

export const LEGACY_KINDS = ["stress", "pair", "chaos", "checks"] as const

export type LegacyKind = (typeof LEGACY_KINDS)[number]

export type LegacySuite = `LEGACY-${LegacyKind}`

export function legacySuite(kind: LegacyKind): LegacySuite {
  return `LEGACY-${kind}`
}

export const LEGACY_SUITES: readonly LegacySuite[] = LEGACY_KINDS.map(legacySuite)

export const STEP_FIELDS = ["stress", "pair", "nested", "placeholders"] as const

export const LEGACY_FIELDS = [
  "stress",
  "pair",
  "checks",
  "chaos",
  "chaosActions",
  "nested",
  "placeholders",
] as const

export type LegacyField = (typeof LEGACY_FIELDS)[number]

export const RUN_ALL_DIR = "verification/desktop/scripts"

export const STEP_DIR = "verification/desktop/scripts/stress-steps"

export const CHAOS_ACTION_DIR = "verification/desktop/scripts/chaos-actions"

export function stepPath(name: string): string {
  return `${STEP_DIR}/${name}.mjs`
}

export function chaosActionPath(name: string): string {
  return `${CHAOS_ACTION_DIR}/${name}.mjs`
}

export const STRESS_RUNNER = "verification/desktop/scripts/conversation-stress.mjs"

export const PAIR_RUNNER = "verification/desktop/scripts/two-replica.mjs"

export const SCRIPTED_RUNNER = "verification/desktop/scripts/scripted-e2e.mjs"

export const CHAOS_RUNNERS = {
  conversation: {
    path: "verification/desktop/scripts/conversation-chaos.mjs",
    writesReport: false,
    takesEvidence: true,
  },
  enterprise: {
    path: "verification/desktop/scripts/enterprise-chaos.mjs",
    writesReport: true,
    takesEvidence: false,
  },
} as const

export type ChaosRunner = keyof typeof CHAOS_RUNNERS

export function isArea(name: unknown): name is Area {
  return (AREAS as readonly unknown[]).includes(name)
}

export function isTier(name: unknown): name is Tier {
  return (TIERS as readonly unknown[]).includes(name)
}

export function isLegacyEmpty(
  list: Readonly<Partial<Record<LegacyField, readonly unknown[]>>>,
): boolean {
  return LEGACY_FIELDS.every((field) => (list[field] ?? []).length === 0)
}

export function legacyPaths(
  list: Readonly<Partial<Record<LegacyField, readonly string[]>>>,
): readonly { readonly field: LegacyField; readonly path: string }[] {
  const named = (field: LegacyField, path: (name: string) => string) =>
    (list[field] ?? []).map((name) => ({ field, path: path(name) }))
  return [
    ...STEP_FIELDS.flatMap((field) => named(field, stepPath)),
    ...named("chaosActions", chaosActionPath),
    ...named("checks", (name) => name),
    ...named("chaos", (name) =>
      Object.hasOwn(CHAOS_RUNNERS, name) ? CHAOS_RUNNERS[name as ChaosRunner].path : name,
    ),
  ]
}
