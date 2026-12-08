import { randomInt } from "node:crypto"
import { existsSync, mkdirSync, readdirSync, writeFileSync } from "node:fs"
import { basename, join, relative, resolve, sep } from "node:path"
import { pathToFileURL } from "node:url"
import { parseArgs } from "node:util"
import type { Check, CheckResult, ProfileName, TaggedCase, Tier } from "./api.ts"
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
import { TIERS } from "./layout.ts"
import { runModel } from "./model-run.ts"
import { runStory, type StartWorld } from "./story.ts"
import { readAreaPlan } from "./tiers.ts"
import { realTimer } from "./time.ts"
import { impliedNeeds, startWorld, stopWorldsOnInterrupt } from "./world.ts"

export type RunOptions = {
  readonly only: readonly string[]
  readonly tier: Tier | undefined
  readonly seed: number
  readonly shard: { readonly index: number; readonly count: number }
  readonly retries: number
  readonly profile: ProfileName | undefined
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

export function matchesOnly(
  entry: LoadedCheck,
  only: readonly string[],
  root: string = repoRoot,
): boolean {
  if (only.length === 0) return true
  const rules: readonly string[] =
    entry.check.kind === "story" ? [entry.check.rule] : entry.check.rules
  const path = relative(root, entry.path).split(sep).join("/")
  return only.some(
    (filter) =>
      filter === entry.area ||
      rules.includes(filter) ||
      path.includes(filter) ||
      basename(entry.path) === filter,
  )
}

export function inShard<T>(
  items: readonly T[],
  shard: { readonly index: number; readonly count: number },
): readonly T[] {
  return items.filter((_, position) => position % shard.count === shard.index - 1)
}

type Planned = LoadedCheck & { readonly profile: ProfileName }

export function plan(
  entries: readonly LoadedCheck[],
  options: RunOptions,
  root: string = evalRoot,
): readonly Planned[] {
  const chosen: Planned[] = []
  for (const entry of entries) {
    if (!matchesOnly(entry, options.only)) continue
    let profile: ProfileName = options.profile ?? "quiet"
    if (options.tier !== undefined) {
      const area = readAreaPlan(join(root, entry.area, "ci.json"))
      const tier = area?.tiers[options.tier]
      if (!tier) continue
      const kind = entry.check.kind === "story" ? "stories" : "modelRuns"
      if (tier.only && !tier.only.includes(kind)) continue
      profile = options.profile ?? tier.profile
    } else if (options.profile === undefined && entry.check.kind === "modelRun") {
      profile = "default"
    }
    chosen.push({ ...entry, profile })
  }
  return inShard(chosen, options.shard)
}

export type RunDependencies = {
  readonly present: Presence
  readonly start: StartWorld
  readonly seconds: () => number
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

export async function runChecks(
  planned: readonly Planned[],
  options: RunOptions,
  dependencies: RunDependencies,
): Promise<readonly TaggedCase[]> {
  const cases: TaggedCase[] = []
  for (const entry of planned) {
    const started = dependencies.seconds()
    const { suite, classname } = suiteOf(entry)
    const check = entry.check
    const needs = impliedNeeds({ ...check.world, needs: check.needs })
    const absent = missing(needs, dependencies.present)
    const run = {
      chaos: chaos.named(entry.profile),
      seed: options.seed,
      start: dependencies.start,
    }
    if (check.kind === "story") {
      const { value, earlier } =
        absent.length > 0
          ? {
              value: { status: "notReached", missing: absent } as CheckResult,
              earlier: [],
            }
          : await withRetries(
              options.retries,
              () => runStory(check, run),
              (result) => result.status === "failed",
            )
      cases.push({
        suite,
        classname,
        rule: check.rule,
        kind: "test",
        scenario: check.scenario,
        title: check.title,
        seconds: dependencies.seconds() - started,
        result: onRetry(value, earlier.length > 0),
      })
      continue
    }
    const { value, earlier } =
      absent.length > 0
        ? {
            value: [...check.invariants, ...check.atEnd].map((invariant) => ({
              rule: invariant.rule,
              scenario: invariant.name,
              title: `${invariant.name} (model run ${check.name})`,
              result: { status: "notReached", missing: absent } as CheckResult,
            })),
            earlier: [],
          }
        : await withRetries(
            options.retries,
            () => runModel(check, run),
            (results) => results.some((entry) => entry.result.status === "failed"),
          )
    const seconds = (dependencies.seconds() - started) / Math.max(1, value.length)
    const failedBefore = new Set(
      earlier.flatMap((attempt) =>
        attempt.filter((each) => each.result.status === "failed").map(caseKey),
      ),
    )
    for (const outcome of value)
      cases.push({
        suite,
        classname,
        kind: "property",
        seconds,
        ...outcome,
        result: onRetry(outcome.result, failedBefore.has(caseKey(outcome))),
      })
  }
  return cases
}

export function summary(cases: readonly TaggedCase[]): string {
  const count = (status: CheckResult["status"]) =>
    cases.filter((entry) => entry.result.status === status).length
  return `eval: ${cases.length} cases, ${count("passed")} passed, ${count("failed")} failed, ${count("notReached")} not reached, ${count("unknown")} unknown`
}

export async function main(argv: readonly string[]): Promise<number> {
  const options = parseRunArgs(argv)
  const timer = realTimer()
  const release = stopWorldsOnInterrupt()
  try {
    const loaded = await Promise.all(discover().map(load))
    const planned = plan(loaded, options)
    process.stderr.write(`eval: seed ${options.seed}, ${planned.length} checks\n`)
    const cases = await runChecks(planned, options, {
      present: detect(systemCapabilityEnv()),
      start: (worldOptions) => startWorld(worldOptions),
      seconds: () => timer.now() / 1000,
    })
    mkdirSync(options.out, { recursive: true })
    writeFileSync(join(options.out, "junit.xml"), junit(cases))
    writeFileSync(
      join(options.out, "results.json"),
      `${JSON.stringify({ seed: options.seed, cases }, null, 2)}\n`,
    )
    for (const entry of cases) {
      const status = entry.result.status
      const why =
        entry.result.status === "failed"
          ? `: ${entry.result.message}${entry.result.detail ? `\n${entry.result.detail}` : ""}`
          : entry.result.status === "notReached"
            ? `: ${entry.result.missing.join(", ")}`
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
