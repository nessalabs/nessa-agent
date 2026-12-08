import { randomInt } from "node:crypto"
import { existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs"
import { basename, join, resolve } from "node:path"
import { pathToFileURL } from "node:url"
import { parseArgs } from "node:util"
import type { Area, Check, CheckResult, ProfileName, TaggedCase, Tier } from "./api.ts"
import { chaos } from "./chaos.ts"
import {
  detect,
  evalRoot,
  missing,
  repoRoot,
  systemCapabilityEnv,
  type Presence,
} from "./capabilities.ts"
import { junit, passedOnRetry } from "./junit.ts"
import { isArea, TIERS } from "./layout.ts"
import { runModel, type ModelRunCase } from "./model-run.ts"
import { systemProcesses } from "./process.ts"
import { changedFiles, NOT_CHANGED, readReaches, selectAreas } from "./reach.ts"
import { runStory, type StartWorld } from "./story.ts"
import { type Engine, ENGINES, isEngine, readAreaPlan } from "./tiers.ts"
import { readWorkspace } from "../../../scripts/ci-plan.mjs"
import { realTimer, type Timer } from "./time.ts"
import { impliedNeeds, startWorld, stopWorldsOnInterrupt } from "./world.ts"

export type RunOptions = {
  readonly only: readonly string[]
  readonly tier: Tier | undefined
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
    if (options.tier !== undefined) {
      const area = readAreaPlan(join(root, entry.area, "ci.json"))
      const tier = area?.tiers[options.tier]
      if (!tier) continue
      const kind = entry.check.kind === "story" ? "stories" : "modelRuns"
      if (tier.only && !tier.only.includes(kind)) continue
      profile = options.profile ?? tier.profile
      budgetMinutes = area?.budgetMinutes[options.tier]
    } else if (options.profile === undefined && entry.check.kind === "modelRun") {
      profile = "default"
    }
    const unreached =
      selected === undefined || selected.has(entry.area as Area) ? undefined : NOT_CHANGED
    chosen.push({
      ...entry,
      profile,
      ...(budgetMinutes === undefined ? {} : { budgetMinutes }),
      ...(unreached === undefined ? {} : { unreached }),
    })
  }
  return inShard(chosen, options.shard)
}

export type RunDependencies = {
  readonly present: Presence
  readonly start: StartWorld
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
  const reached = new AbortController()
  const cleared = new AbortController()
  void sleep((budget * 60 - spentSeconds) * 1000, cleared.signal).then(() => {
    if (!cleared.signal.aborted)
      reached.abort(
        `over budget: ${entry.area} ran out of its ${budget} minutes while this check ran`,
      )
  })
  return { signal: reached.signal, clear: () => cleared.abort() }
}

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
  const absent = missing(needsOf(check), dependencies.present)
  if (absent.length > 0)
    return everyCase(check, { status: "notReached", missing: absent }).map(
      tagged(dependencies.seconds() - started),
    )
  const limit = deadline(entry, spent, dependencies.sleep)
  const run = {
    chaos: chaos.named(entry.profile),
    seed: options.seed,
    start: dependencies.start,
    abort: limit.signal,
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
      () => runModel(check, run),
      (results) => results.some((each) => each.result.status === "failed") && retryable(),
    )
    const outcomes = finalCases(value, earlier)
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

export function writeReceipts(
  out: string,
  seed: number,
  cases: readonly TaggedCase[],
): void {
  mkdirSync(out, { recursive: true })
  writeFileSync(join(out, "junit.xml"), junit(cases))
  writeFileSync(
    join(out, "results.json"),
    `${JSON.stringify({ seed, cases }, null, 2)}\n`,
  )
}

export function summary(cases: readonly TaggedCase[]): string {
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
    writeReceipts(options.out, options.seed, [])
    const cases = await runChecks(planned, options, {
      present: detect(systemCapabilityEnv()),
      start: (worldOptions) => startWorld(worldOptions),
      seconds: () => timer.now() / 1000,
      sleep: timer.sleep,
      record: (sofar) => writeReceipts(options.out, options.seed, sofar),
    })
    for (const entry of cases) {
      const status = entry.result.status
      const why =
        entry.result.status === "failed"
          ? `: ${entry.result.message}${entry.result.detail ? `\n${entry.result.detail}` : ""}`
          : entry.result.status === "notReached"
            ? `: ${entry.result.reason ?? entry.result.missing.join(", ")}`
            : ""
      process.stdout.write(
        `${status} [${entry.rule}|${entry.kind}|${entry.scenario}] ${entry.title}${why}\n`,
      )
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
