import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { parseArgs } from "node:util"
import type { LegacyCase, Tier } from "../src/api.ts"
import { evalRoot, repoRoot } from "../src/capabilities.ts"
import { junit } from "../src/junit.ts"
import { systemProcesses, type ProcessPort } from "../src/process.ts"
import { readAreaPlan } from "../src/tiers.ts"
import { realTimer, type Timer } from "../src/time.ts"
import {
  casesOf,
  invocations,
  placeholderCases,
  type Invocation,
  type Outcome,
} from "./cases.ts"
import { LEGACY_AREAS, readLegacyLists, type LegacyList } from "./lists.ts"

export const LEGACY_KINDS = ["stress", "pair", "chaos", "checks"] as const

const TIERS: readonly Tier[] = ["pr", "merge", "full", "chaos", "nightly", "perf"]

export type LegacyOptions = {
  readonly areas: readonly string[]
  readonly tier: Tier | undefined
  readonly kinds: ReadonlySet<string>
  readonly only: ReadonlySet<string>
  readonly evidence: string | undefined
  readonly out: string | undefined
}

export type LegacyDeps = {
  readonly processes: ProcessPort
  readonly timer: Timer
  readonly env: Readonly<Record<string, string>>
  readonly repoRoot: string
  readonly evalRoot: string
}

function list(text: string | undefined): readonly string[] {
  return (text ?? "")
    .split(",")
    .map((each) => each.trim())
    .filter(Boolean)
}

export function parseLegacyArgs(argv: readonly string[]): LegacyOptions {
  const { values } = parseArgs({
    args: [...argv],
    options: {
      area: { type: "string" },
      tier: { type: "string" },
      kinds: { type: "string" },
      only: { type: "string" },
      evidence: { type: "string" },
      out: { type: "string" },
    },
    strict: true,
  })
  const areas =
    values.area === undefined || values.area === "all"
      ? [...LEGACY_AREAS]
      : list(values.area)
  for (const area of areas)
    if (!(LEGACY_AREAS as readonly string[]).includes(area))
      throw new Error(`--area takes all or ${LEGACY_AREAS.join(", ")}`)
  if (values.tier !== undefined && !TIERS.includes(values.tier as Tier))
    throw new Error(`--tier takes one of ${TIERS.join(", ")}`)
  const kinds = values.kinds === undefined ? [...LEGACY_KINDS] : list(values.kinds)
  for (const kind of kinds)
    if (!(LEGACY_KINDS as readonly string[]).includes(kind))
      throw new Error(`--kinds takes ${LEGACY_KINDS.join(", ")}`)
  return {
    areas,
    tier: values.tier as Tier | undefined,
    kinds: new Set(kinds),
    only: new Set(list(values.only)),
    evidence: values.evidence,
    out: values.out,
  }
}

export function inTier(evalDir: string, area: string, tier: Tier | undefined): boolean {
  if (tier === undefined) return true
  const plan = readAreaPlan(join(evalDir, area, "ci.json"))
  return plan === undefined || plan.tiers[tier] !== undefined
}

function readReport(path: string): unknown {
  if (!existsSync(path)) return undefined
  try {
    return JSON.parse(readFileSync(path, "utf8"))
  } catch {
    return undefined
  }
}

async function runOne(
  invocation: Invocation,
  reportPath: string,
  deps: LegacyDeps,
  tag: string,
): Promise<Outcome> {
  const started = deps.timer.now()
  const child = deps.processes.spawn({
    command: invocation.command,
    args: invocation.writesReport
      ? [...invocation.args, "--out", reportPath]
      : invocation.args,
    env: deps.env,
    cwd: deps.repoRoot,
    tag,
  })
  const status = await child.exited
  writeFileSync(reportPath.replace(/\.json$/, ".log"), child.output())
  return {
    code: status.code,
    signal: status.signal,
    report: invocation.writesReport ? readReport(reportPath) : undefined,
    output: child.output(),
    seconds: (deps.timer.now() - started) / 1000,
  }
}

export async function runLegacy(
  options: LegacyOptions,
  deps: LegacyDeps,
): Promise<readonly LegacyCase[]> {
  const chosen = (name: string) => options.only.size === 0 || options.only.has(name)
  const evidence = options.evidence ?? mkdtempSync(join(tmpdir(), "nessa-eval-legacy-"))
  mkdirSync(evidence, { recursive: true })
  const lists: readonly LegacyList[] = readLegacyLists(deps.evalRoot).filter(
    (each) =>
      options.areas.includes(each.area) && inTier(deps.evalRoot, each.area, options.tier),
  )
  const cases: LegacyCase[] = []
  for (const each of lists) {
    if (options.kinds.has("stress")) cases.push(...placeholderCases(each, chosen))
    const planned = invocations(each, options.kinds, chosen)
    for (const [index, invocation] of planned.entries()) {
      const reportPath = join(evidence, `${each.area}-${invocation.suite}-${index}.json`)
      const outcome = await runOne(
        invocation,
        reportPath,
        deps,
        `legacy-${each.area}-${index}`,
      )
      cases.push(...casesOf(each.area, invocation, outcome))
    }
  }
  return cases
}

export async function main(argv: readonly string[]): Promise<number> {
  const options = parseLegacyArgs(argv)
  const env = Object.fromEntries(
    Object.entries(process.env).filter(
      (entry): entry is [string, string] => entry[1] !== undefined,
    ),
  )
  const cases = await runLegacy(options, {
    processes: systemProcesses(),
    timer: realTimer(),
    env,
    repoRoot,
    evalRoot,
  })
  const xml = junit(cases, "nessa-eval-legacy")
  if (options.out) {
    const path = resolve(options.out)
    mkdirSync(dirname(path), { recursive: true })
    writeFileSync(path, xml)
  } else process.stdout.write(xml)
  return cases.some((entry) => entry.result.status === "failed") ? 1 : 0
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
