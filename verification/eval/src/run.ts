import { randomInt } from "node:crypto"
import { existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs"
import { basename, join, resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { parseArgs } from "node:util"
import type {
  Area,
  Capability,
  Check,
  CheckResult,
  ProfileName,
  ReceiptCase,
  RunCase,
  TaggedCase,
  Tier,
} from "./api.ts"
import { chaos } from "./chaos.ts"
import {
  type Absence,
  absences,
  evalRoot,
  isCapability,
  missing,
  warpClash,
  presence,
  repoRoot,
  systemCapabilityEnv,
} from "./capabilities.ts"
import { caseName, junit, passedOnRetry } from "./junit.ts"
import { AREAS, isArea, TIERS } from "./layout.ts"
import { exploreModel, shrinkFailure, type ModelRunCase } from "./model-run.ts"
import { systemProcesses } from "./process.ts"
import { changedFiles, NOT_CHANGED, readReaches, selectAreas } from "./reach.ts"
import { readReplaced, type Replacement, replacementFailures } from "./replaced.ts"
import { type LateStops, lateStops, runStory, type StartWorld } from "./story.ts"
import { type Engine, ENGINES, isEngine, readAreaPlan } from "./tiers.ts"
import { readWorkspace } from "../../../scripts/ci-plan.mjs"
import { realTimer, type Timer } from "./time.ts"
import {
  checkDeclaration,
  impliedNeeds,
  startWorld,
  stopWorldsOnInterrupt,
  systemWorldDependencies,
} from "./world.ts"

export type RunOptions = {
  readonly only: readonly string[]
  readonly tier: Tier | undefined
  readonly require: readonly Capability[]
  readonly seed: number
  readonly shard: { readonly index: number; readonly count: number }
  readonly retries: number
  readonly profile: ProfileName | undefined
  readonly engine: Engine | undefined
  readonly changedFrom: string | undefined
  readonly out: string
}

export type CheckFile = {
  readonly area: string
  readonly path: string
}

export type LoadedCheck = CheckFile & { readonly check: Check }

export function parseShard(text: string): {
  readonly index: number
  readonly count: number
} {
  const match = /^(\d+)\/(\d+)$/.exec(text)
  const index = Number(match?.[1])
  const count = Number(match?.[2])
  if (!match || count < 1 || index < 1 || index > count)
    throw new Error(`--shard takes i/n with 1 <= i <= n, not ${text}`)
  return { index, count }
}

const PROFILES: readonly ProfileName[] = ["quiet", "default", "brutal"]

export function parseRunArgs(argv: readonly string[]): RunOptions {
  const { values } = parseArgs({
    args: [...argv],
    options: {
      only: { type: "string", multiple: true },
      tier: { type: "string" },
      require: { type: "string", multiple: true },
      seed: { type: "string" },
      shard: { type: "string" },
      retries: { type: "string" },
      profile: { type: "string" },
      engine: { type: "string" },
      "changed-from": { type: "string" },
      out: { type: "string" },
    },
    strict: true,
  })
  const tier = values.tier
  if (tier !== undefined && !TIERS.includes(tier as Tier))
    throw new Error(`unknown tier ${tier}`)
  const require = (values.require ?? []).map((name) => {
    if (!isCapability(name)) throw new Error(`unknown capability ${name}`)
    return name
  })
  const profile = values.profile
  if (profile !== undefined && !PROFILES.includes(profile as ProfileName))
    throw new Error(`unknown profile ${profile}`)
  const engine = values.engine
  if (engine !== undefined && !isEngine(engine))
    throw new Error(`--engine takes ${ENGINES.join(" or ")}, not ${engine}`)
  const changedFrom = values["changed-from"]
  if (changedFrom !== undefined && changedFrom.trim() === "")
    throw new Error("--changed-from takes a git ref")
  const seed = values.seed === undefined ? randomInt(1, 2 ** 31) : Number(values.seed)
  if (!Number.isSafeInteger(seed))
    throw new Error(`--seed takes an integer, not ${values.seed}`)
  const retries = Number(values.retries ?? "0")
  if (!Number.isInteger(retries) || retries < 0)
    throw new Error(`--retries takes a count, not ${values.retries}`)
  return {
    only: values.only ?? [],
    tier: tier as Tier | undefined,
    require,
    seed,
    shard: values.shard === undefined ? { index: 1, count: 1 } : parseShard(values.shard),
    retries,
    profile: profile as ProfileName | undefined,
    engine,
    changedFrom,
    out: resolve(values.out ?? join(repoRoot, "target/eval")),
  }
}

export function discover(root: string = evalRoot): readonly CheckFile[] {
  const files: CheckFile[] = []
  for (const area of readdirSync(root, { withFileTypes: true })) {
    if (!area.isDirectory()) continue
    const stories = join(root, area.name, "stories")
    if (!existsSync(stories)) continue
    for (const file of readdirSync(stories).sort()) {
      if (file.endsWith(".ts") && !file.endsWith(".test.ts"))
        files.push({ area: area.name, path: join(stories, file) })
    }
  }
  return files.sort((left, right) => left.path.localeCompare(right.path))
}

function isCheck(value: unknown): value is Check {
  if (typeof value !== "object" || value === null || !Object.hasOwn(value, "kind"))
    return false
  const kind = (value as { kind: unknown }).kind
  return kind === "story" || kind === "modelRun"
}

export async function load(file: CheckFile): Promise<LoadedCheck> {
  const module = (await import(pathToFileURL(file.path).href)) as { default?: unknown }
  if (!isCheck(module.default))
    throw new Error(`${file.path} must export a story or a model run as default`)
  return { ...file, check: module.default }
}

export function matchesOnly(entry: LoadedCheck, only: readonly string[]): boolean {
  if (only.length === 0) return true
  const rules: readonly string[] =
    entry.check.kind === "story" ? [entry.check.rule] : entry.check.rules
  return only.some(
    (filter) =>
      filter === entry.area || rules.includes(filter) || basename(entry.path) === filter,
  )
}

export function unmatchedOnly(
  entries: readonly LoadedCheck[],
  only: readonly string[],
): readonly string[] {
  return only.filter(
    (filter) => !isArea(filter) && !entries.some((entry) => matchesOnly(entry, [filter])),
  )
}

function declarationMistake(check: Check): CheckResult | undefined {
  try {
    checkDeclaration({ ...check.world, needs: check.needs })
    return undefined
  } catch (error) {
    return {
      status: "failed",
      message: `the check's world is declared wrong: ${error instanceof Error ? error.message : String(error)}`,
    }
  }
}

function needsOf(check: Check) {
  return impliedNeeds({ ...check.world, needs: check.needs })
}

export function runsOnEngine(check: Check, engine: Engine | undefined): boolean {
  if (engine === undefined) return true
  const windows = needsOf(check).filter((need) => need.startsWith("world.window."))
  return windows.length === 0 || windows.includes(`world.window.${engine}`)
}

export function inShard<T>(
  items: readonly T[],
  shard: { readonly index: number; readonly count: number },
): readonly T[] {
  return items.filter((_, position) => position % shard.count === shard.index - 1)
}

export type Planned = LoadedCheck & {
  readonly profile: ProfileName
  readonly budgetMinutes?: number
  readonly checkMinutes?: number
  readonly unreached?: string
}

export function plan(
  entries: readonly LoadedCheck[],
  options: RunOptions,
  root: string = evalRoot,
  selected?: ReadonlyMap<Area, string>,
): readonly Planned[] {
  const chosen: Planned[] = []
  for (const entry of entries) {
    if (!matchesOnly(entry, options.only)) continue
    if (!runsOnEngine(entry.check, options.engine)) continue
    let profile: ProfileName = options.profile ?? "quiet"
    let budgetMinutes: number | undefined
    let checkMinutes: number | undefined
    if (options.tier !== undefined) {
      const area = readAreaPlan(join(root, entry.area, "ci.json"))
      const tier = area?.tiers[options.tier]
      if (!tier) continue
      const kind = entry.check.kind === "story" ? "stories" : "modelRuns"
      if (tier.only && !tier.only.includes(kind)) continue
      profile = options.profile ?? tier.profile
      budgetMinutes = area?.budgetMinutes[options.tier]
      checkMinutes = area?.checkMinutes[options.tier]
    } else if (options.profile === undefined && entry.check.kind === "modelRun") {
      profile = "default"
    }
    const unreached =
      selected === undefined || selected.has(entry.area as Area) ? undefined : NOT_CHANGED
    chosen.push({
      ...entry,
      profile,
      ...(budgetMinutes === undefined ? {} : { budgetMinutes }),
      ...(checkMinutes === undefined ? {} : { checkMinutes }),
      ...(unreached === undefined ? {} : { unreached }),
    })
  }
  return inShard(chosen, options.shard)
}

export type RunDependencies = {
  readonly absence: Absence
  readonly start: StartWorld
  readonly late: LateStops
  readonly seconds: () => number
  readonly sleep: Timer["sleep"]
  readonly record?: (cases: readonly TaggedCase[]) => void
}

function suiteOf(entry: CheckFile) {
  return {
    suite: `eval.${entry.area}`,
    classname: `eval.${entry.area}.${basename(entry.path, ".ts")}`,
  }
}

async function withRetries<T>(
  retries: number,
  attempt: () => Promise<T>,
  failed: (value: T) => boolean,
): Promise<{ readonly value: T; readonly earlier: readonly T[] }> {
  const earlier: T[] = []
  let value = await attempt()
  for (let round = 0; round < retries && failed(value); round += 1) {
    earlier.push(value)
    value = await attempt()
  }
  return { value, earlier }
}

const onRetry = (result: CheckResult, failedBefore: boolean): CheckResult =>
  failedBefore && result.status === "passed" ? passedOnRetry() : result

const caseKey = (entry: { readonly rule: string; readonly scenario: string }) =>
  `${entry.rule}|${entry.scenario}`

export function finalCases(
  last: readonly ModelRunCase[],
  earlier: readonly (readonly ModelRunCase[])[],
): readonly ModelRunCase[] {
  const failedBefore = new Map<string, ModelRunCase>()
  for (const attempt of earlier)
    for (const each of attempt)
      if (each.result.status === "failed") failedBefore.set(caseKey(each), each)
  const seen = new Set(last.map(caseKey))
  const absent = [...failedBefore].filter(([key]) => !seen.has(key))
  return [
    ...last.map((each) => ({
      ...each,
      result: onRetry(each.result, failedBefore.has(caseKey(each))),
    })),
    ...absent.map(([, each]) => {
      const before = each.result.status === "failed" ? each.result : undefined
      return {
        ...each,
        result: {
          status: "failed" as const,
          message: `failed on an earlier attempt and was not reached on the last: ${before?.message ?? ""}`,
          ...(before?.detail === undefined ? {} : { detail: before.detail }),
        },
      }
    }),
  ]
}

function everyCase(check: Check, result: CheckResult) {
  if (check.kind === "story")
    return [
      {
        rule: check.rule,
        kind: "test" as const,
        scenario: check.scenario,
        title: check.title,
        result,
      },
    ]
  return [...check.invariants, ...check.atEnd].map((invariant) => ({
    rule: invariant.rule,
    kind: "property" as const,
    scenario: invariant.name,
    title: `${invariant.name} (model run ${check.name})`,
    result,
  }))
}

function overBudget(entry: Planned, spentSeconds: number): CheckResult | undefined {
  if (entry.budgetMinutes === undefined || spentSeconds < entry.budgetMinutes * 60)
    return undefined
  return {
    status: "failed",
    message: `over budget: ${entry.area} had used ${(spentSeconds / 60).toFixed(1)} of its ${entry.budgetMinutes} minutes before this check started`,
  }
}

function deadline(
  entry: Planned,
  spentSeconds: number,
  sleep: Timer["sleep"],
): { readonly signal?: AbortSignal; clear(): void } {
  const budget = entry.budgetMinutes
  if (budget === undefined) return { clear: () => {} }
  const left = budget * 60 - spentSeconds
  const own = entry.checkMinutes === undefined ? left : entry.checkMinutes * 60
  const reason =
    own < left
      ? `over its time: this check ran past the ${entry.checkMinutes} minutes one ${entry.area} check may take`
      : `over budget: ${entry.area} ran out of its ${budget} minutes while this check ran`
  const reached = new AbortController()
  const cleared = new AbortController()
  void sleep(Math.min(own, left) * 1000, cleared.signal).then(() => {
    if (!cleared.signal.aborted) reached.abort(reason)
  })
  return { signal: reached.signal, clear: () => cleared.abort() }
}

export const SHRINK_RERUNS = 80
export const SHRINK_TRIES = 2
export const SHRINK_MINUTES = 5

async function runOne(
  entry: Planned,
  options: RunOptions,
  dependencies: RunDependencies,
  areaStarted: Map<string, number>,
): Promise<readonly TaggedCase[]> {
  const { suite, classname } = suiteOf(entry)
  const check = entry.check
  const tagged = (seconds: number) => (each: ReturnType<typeof everyCase>[number]) => ({
    suite,
    classname,
    seconds,
    ...each,
  })
  if (entry.unreached !== undefined)
    return everyCase(check, {
      status: "notReached",
      missing: [],
      reason: entry.unreached,
    }).map(tagged(0))
  const started = dependencies.seconds()
  if (!areaStarted.has(entry.area)) areaStarted.set(entry.area, started)
  const spent = started - (areaStarted.get(entry.area) as number)
  const over = overBudget(entry, spent)
  if (over) return everyCase(check, over).map(tagged(0))
  const declared = declarationMistake(check)
  if (declared !== undefined)
    return everyCase(check, declared).map(tagged(dependencies.seconds() - started))
  const absent = missing(needsOf(check), presence(dependencies.absence))
  if (absent.length > 0)
    return everyCase(check, { status: "notReached", missing: absent }).map(
      tagged(dependencies.seconds() - started),
    )
  const clash = warpClash(needsOf(check))
  if (clash !== undefined)
    return everyCase(check, {
      status: "notReached",
      missing: clash.warps,
      reason: clash.reason,
    }).map(tagged(dependencies.seconds() - started))
  const limit = deadline(entry, spent, dependencies.sleep)
  const run = {
    chaos: chaos.named(entry.profile),
    seed: options.seed,
    start: dependencies.start,
    late: dependencies.late,
    abort: limit.signal,
  }
  const shrinking = {
    reruns: SHRINK_RERUNS,
    tries: SHRINK_TRIES,
    source: entry.path,
    write: (file: string, text: string) => {
      const folder = join(options.out, "shrunk")
      mkdirSync(folder, { recursive: true })
      writeFileSync(join(folder, file), text)
      return join(folder, file)
    },
  }
  const retryable = () => limit.signal?.aborted !== true
  try {
    if (check.kind === "story") {
      const { value, earlier } = await withRetries(
        options.retries,
        () => runStory(check, run),
        (result) => result.status === "failed" && retryable(),
      )
      return [
        {
          suite,
          classname,
          rule: check.rule,
          kind: "test",
          scenario: check.scenario,
          title: check.title,
          seconds: dependencies.seconds() - started,
          result: onRetry(value, earlier.length > 0),
        },
      ]
    }
    const { value, earlier } = await withRetries(
      options.retries,
      () => exploreModel(check, run),
      (explored) =>
        explored.cases.some((each) => each.result.status === "failed") && retryable(),
    )
    const capped = new AbortController()
    const capOver = new AbortController()
    void dependencies.sleep(SHRINK_MINUTES * 60 * 1000, capOver.signal).then(() => {
      if (!capOver.signal.aborted)
        capped.abort(`shrink ran out of its ${SHRINK_MINUTES} minutes`)
    })
    const last = await shrinkFailure(
      check,
      {
        ...run,
        abort: limit.signal
          ? AbortSignal.any([limit.signal, capped.signal])
          : capped.signal,
      },
      value,
      shrinking,
    ).finally(() => capOver.abort())
    const outcomes = finalCases(
      last,
      earlier.map((each) => each.cases),
    )
    const seconds = (dependencies.seconds() - started) / Math.max(1, outcomes.length)
    return outcomes.map((outcome) => ({
      suite,
      classname,
      kind: "property" as const,
      seconds,
      ...outcome,
    }))
  } finally {
    limit.clear()
  }
}

export async function runChecks(
  planned: readonly Planned[],
  options: RunOptions,
  dependencies: RunDependencies,
): Promise<readonly TaggedCase[]> {
  const cases: TaggedCase[] = []
  const areaStarted = new Map<string, number>()
  for (const entry of planned) {
    cases.push(...(await runOne(entry, options, dependencies, areaStarted)))
    dependencies.record?.(cases)
  }
  return cases
}

export type TierFloor = {
  readonly area: Area
  readonly tier: Tier
  readonly requires: readonly Capability[]
}

function wholeArea(
  area: Area,
  options: RunOptions,
  selected: ReadonlyMap<Area, string> | undefined,
): boolean {
  return (
    (options.only.length === 0 || options.only.includes(area)) &&
    (selected === undefined || selected.has(area))
  )
}

export function tierFloors(
  planned: readonly Planned[],
  options: RunOptions,
  root: string = evalRoot,
  selected?: ReadonlyMap<Area, string>,
): readonly TierFloor[] {
  const tier = options.tier
  if (tier === undefined) return []
  const floors: TierFloor[] = []
  for (const area of AREAS) {
    const chosen = readAreaPlan(join(root, area, "ci.json"))?.tiers[tier]
    if (!chosen) continue
    if (selected !== undefined && !selected.has(area)) continue
    if (
      !wholeArea(area, options, selected) &&
      !planned.some((entry) => entry.area === area)
    )
      continue
    floors.push({ area, tier, requires: chosen.requires })
  }
  return floors
}

export function requiredCases(
  required: readonly Capability[],
  absence: Absence,
): readonly RunCase[] {
  return required.flatMap((capability) => {
    const why = absence(capability)
    if (why === undefined) return []
    return [
      {
        suite: "eval",
        classname: "eval.required",
        title: `this run requires ${capability}`,
        seconds: 0,
        result: {
          status: "failed" as const,
          message: `this run requires ${capability}, which is absent: ${why}`,
        },
      },
    ]
  })
}

export function floorCases(
  floors: readonly TierFloor[],
  absence: Absence,
): readonly RunCase[] {
  return floors.flatMap((floor) =>
    floor.requires.flatMap((capability) => {
      const why = absence(capability)
      if (why === undefined) return []
      const message = `${floor.area} tier ${floor.tier} requires ${capability}, which is absent: ${why}`
      return [
        {
          suite: `eval.${floor.area}`,
          classname: `eval.${floor.area}.tier-floor`,
          title: `${floor.area} tier ${floor.tier} requires ${capability}`,
          seconds: 0,
          result: { status: "failed" as const, message },
        },
      ]
    }),
  )
}

function owns(check: Check, rule: string, scenario: string): boolean {
  return check.kind === "story"
    ? check.rule === rule && check.scenario === scenario
    : check.rules.some((owned) => owned === rule)
}

export function replacementCases(
  loaded: readonly LoadedCheck[],
  planned: readonly Planned[],
  cases: readonly TaggedCase[],
  options: RunOptions,
  root: string = evalRoot,
  selected?: ReadonlyMap<Area, string>,
): readonly RunCase[] {
  const tier = options.tier
  if (tier === undefined) return []
  const inTier = plan(
    loaded,
    { ...options, engine: undefined, shard: { index: 1, count: 1 } },
    root,
    selected,
  )
  const found: RunCase[] = []
  for (const area of AREAS) {
    if (!wholeArea(area, options, selected)) continue
    const list = readReplaced(join(root, area, "replaced.json"))
    if (list === undefined) continue
    if (list.area !== area)
      throw new Error(`${join(root, area, "replaced.json")} names the area ${list.area}`)
    const ownedBy = (entries: readonly Planned[], rule: string, scenario: string) =>
      entries.some((entry) => entry.area === area && owns(entry.check, rule, scenario))
    const here: Replacement[] = list.replaced.map((replacement) => ({
      path: replacement.path,
      cases: replacement.cases.filter((entry) =>
        ownedBy(inTier, entry.rule, entry.scenario)
          ? ownedBy(planned, entry.rule, entry.scenario)
          : options.shard.index === 1,
      ),
    }))
    const results = cases.filter((entry) => entry.suite === `eval.${area}`)
    for (const failure of replacementFailures(here, results, tier))
      found.push({
        suite: `eval.${area}`,
        classname: `eval.${area}.replaced`,
        title: `replaces ${failure.path}: ${failure.rule}|${failure.scenario}`,
        seconds: 0,
        result: { status: "failed", message: failure.message },
      })
  }
  return found
}

export function lateCases(
  reports: readonly { readonly verdict: string; readonly problems: readonly string[] }[],
): readonly RunCase[] {
  return reports
    .filter((report) => report.verdict === "fail")
    .map((report) => ({
      suite: "eval",
      classname: "eval.late-world",
      title: "late world stop",
      seconds: 0,
      result: {
        status: "failed" as const,
        message: "a world that started after its check's deadline did not stop clean",
        detail: report.problems.join("\n"),
      },
    }))
}

export function writeReceipts(
  out: string,
  seed: number,
  cases: readonly ReceiptCase[],
): void {
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, "junit.xml"), junit(cases))
  writeFileSync(
    join(out, "results.json"),
    `${JSON.stringify({ seed, cases }, null, 2)}\n`,
  )
}

export function summary(cases: readonly ReceiptCase[]): string {
  const count = (status: CheckResult["status"]) =>
    cases.filter((entry) => entry.result.status === status).length
  return `eval: ${cases.length} cases, ${count("passed")} passed, ${count("failed")} failed, ${count("notReached")} not reached, ${count("unknown")} unknown`
}

function areasChanged(ref: string): ReadonlyMap<Area, string> {
  const env = Object.fromEntries(
    Object.entries(process.env).filter(
      (entry): entry is [string, string] => entry[1] !== undefined,
    ),
  )
  const changed = changedFiles(systemProcesses(), {
    ref,
    root: repoRoot,
    env,
    tag: `eval-changed-${process.pid}`,
  })
  const selected = selectAreas(readReaches(evalRoot), changed, readWorkspace(repoRoot))
  for (const [area, why] of selected)
    process.stderr.write(`eval: ${area} reached: ${why}\n`)
  process.stderr.write(
    `eval: ${changed.length} files changed from ${ref}, ${selected.size} areas reached\n`,
  )
  return selected
}

export async function main(argv: readonly string[]): Promise<number> {
  const options = parseRunArgs(argv)
  const timer = realTimer()
  const release = stopWorldsOnInterrupt()
  try {
    const loaded = await Promise.all(discover().map(load))
    const unmatched = unmatchedOnly(loaded, options.only)
    if (unmatched.length > 0) {
      process.stderr.write(
        `eval: --only ${unmatched.join(", ")} matches no area, rule or check file\n`,
      )
      return 2
    }
    const selected =
      options.changedFrom === undefined ? undefined : areasChanged(options.changedFrom)
    const planned = plan(loaded, options, evalRoot, selected)
    process.stderr.write(`eval: seed ${options.seed}, ${planned.length} checks\n`)
    const capabilities = systemCapabilityEnv()
    const absence = absences(capabilities)
    const floor = [
      ...requiredCases(options.require, absence),
      ...floorCases(tierFloors(planned, options, evalRoot, selected), absence),
    ]
    writeReceipts(options.out, options.seed, floor)
    const late = lateStops()
    const spans = new Map<string, { from: number; to: number; checks: number }>()
    let lastRecorded = timer.now()
    const checked = await runChecks(planned, options, {
      absence,
      start: (worldOptions) =>
        startWorld(worldOptions, { ...systemWorldDependencies(), capabilities }),
      late,
      seconds: () => timer.now() / 1000,
      sleep: timer.sleep,
      record: (sofar) => {
        writeReceipts(options.out, options.seed, [...floor, ...sofar])
        const now = timer.now()
        const suite = sofar.at(-1)?.suite
        if (suite !== undefined) {
          const span = spans.get(suite) ?? { from: lastRecorded, to: now, checks: 0 }
          spans.set(suite, { from: span.from, to: now, checks: span.checks + 1 })
        }
        lastRecorded = now
      },
    })
    for (const [suite, span] of spans)
      process.stderr.write(
        `${suite}: ${span.checks} checks in ${((span.to - span.from) / 60_000).toFixed(1)} minutes\n`,
      )
    const cases: readonly ReceiptCase[] = [
      ...floor,
      ...checked,
      ...replacementCases(loaded, planned, checked, options, evalRoot, selected),
      ...lateCases(await late.settle()),
    ]
    writeReceipts(options.out, options.seed, cases)
    for (const entry of cases) {
      const status = entry.result.status
      const why =
        entry.result.status === "failed"
          ? `: ${entry.result.message}${entry.result.detail ? `\n${entry.result.detail}` : ""}`
          : entry.result.status === "notReached"
            ? `: ${entry.result.reason ?? entry.result.missing.join(", ")}`
            : ""
      process.stdout.write(`${status} ${caseName(entry)}${why}\n`)
    }
    process.stdout.write(
      `${summary(cases)}\nreceipts: ${join(options.out, "junit.xml")}\n`,
    )
    return cases.some((entry) => entry.result.status === "failed") ? 1 : 0
  } finally {
    release()
  }
}

if (import.meta.main) {
  process.exitCode = 2
  main(process.argv.slice(2)).then(
    (code) => process.exit(code),
    (error: unknown) => {
      process.stderr.write(
        `${error instanceof Error ? (error.stack ?? error.message) : String(error)}\n`,
      )
      process.exit(2)
    },
  )
}
