import { randomBytes } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { parseArgs } from "node:util"
import type { LegacyCase, ProcessSpec, Tier } from "../src/api.ts"
import { evalRoot, repoRoot } from "../src/capabilities.ts"
import { junit } from "../src/junit.ts"
import { systemProcesses, type ProcessPort } from "../src/process.ts"
import { createSupervisor } from "../src/supervisor.ts"
import { readAreaPlan } from "../src/tiers.ts"
import { realTimer, type Timer } from "../src/time.ts"
import {
  casesOf,
  invocations,
  placeholderCases,
  type Invocation,
  type Outcome,
} from "./cases.ts"
import { AREAS, LEGACY_KINDS, TIERS } from "../src/layout.ts"
import { readLegacyLists, type LegacyList } from "./lists.ts"

export type LegacyOptions = {
  readonly areas: readonly string[]
  readonly tier: Tier | undefined
  readonly kinds: ReadonlySet<string>
  readonly only: ReadonlySet<string>
  readonly evidence: string | undefined
  readonly out: string | undefined
  readonly timeoutMinutes: number
}

export type LegacyDeps = {
  readonly processes: ProcessPort
  readonly timer: Timer
  readonly env: Readonly<Record<string, string>>
  readonly repoRoot: string
  readonly evalRoot: string
  readonly interrupt?: AbortSignal
}

export const DEFAULT_TIMEOUT_MINUTES = 90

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
      timeout: { type: "string" },
    },
    strict: true,
  })
  const areas =
    values.area === undefined || values.area === "all" ? [...AREAS] : list(values.area)
  for (const area of areas)
    if (!(AREAS as readonly string[]).includes(area))
      throw new Error(`--area takes all or ${AREAS.join(", ")}`)
  if (values.tier !== undefined && !TIERS.includes(values.tier as Tier))
    throw new Error(`--tier takes one of ${TIERS.join(", ")}`)
  const kinds = values.kinds === undefined ? [...LEGACY_KINDS] : list(values.kinds)
  for (const kind of kinds)
    if (!(LEGACY_KINDS as readonly string[]).includes(kind))
      throw new Error(`--kinds takes ${LEGACY_KINDS.join(", ")}`)
  const timeoutMinutes = Number(values.timeout ?? DEFAULT_TIMEOUT_MINUTES)
  if (!Number.isFinite(timeoutMinutes) || timeoutMinutes <= 0)
    throw new Error(`--timeout takes minutes, not ${values.timeout}`)
  return {
    areas,
    tier: values.tier as Tier | undefined,
    kinds: new Set(kinds),
    only: new Set(list(values.only)),
    evidence: values.evidence,
    out: values.out,
    timeoutMinutes,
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

export function invocationTag(area: string, index: number): string {
  return `legacy-${area}-${index}-${process.pid}-${randomBytes(6).toString("hex")}`
}

type Ending = "exited" | "timedOut" | "interrupted"

function interrupted(signal: AbortSignal | undefined): Promise<"interrupted"> {
  return new Promise((resolve) => {
    if (!signal) return
    if (signal.aborted) resolve("interrupted")
    else signal.addEventListener("abort", () => resolve("interrupted"), { once: true })
  })
}

export async function runInvocation(
  invocation: Invocation,
  reportPath: string,
  deps: LegacyDeps,
  options: { readonly tag: string; readonly timeoutMs: number },
): Promise<Outcome> {
  const root = realpathSync(mkdtempSync(join(tmpdir(), `nessa-eval-${options.tag}-`)))
  try {
    return await superviseRunner(invocation, reportPath, deps, { ...options, root })
  } finally {
    rmSync(root, { recursive: true, force: true })
  }
}

export function evidenceFolder(reportPath: string): string {
  return reportPath.replace(/\.json$/, "")
}

export function runnerArgs(
  invocation: Invocation,
  reportPath: string,
): readonly string[] {
  return [
    ...invocation.args,
    ...(invocation.writesReport ? ["--out", reportPath] : []),
    ...(invocation.takesEvidence ? ["--evidence", evidenceFolder(reportPath)] : []),
  ]
}

async function superviseRunner(
  invocation: Invocation,
  reportPath: string,
  deps: LegacyDeps,
  options: { readonly tag: string; readonly timeoutMs: number; readonly root: string },
): Promise<Outcome> {
  const started = deps.timer.now()
  const supervisor = createSupervisor({
    worldId: options.tag,
    processes: deps.processes,
    timer: deps.timer,
    root: options.root,
  })
  const spec: ProcessSpec = {
    name: "runner",
    needs: [],
    command: invocation.command,
    args: runnerArgs(invocation, reportPath),
    env: { ...deps.env, TMPDIR: options.root },
    cwd: deps.repoRoot,
    ready: async () => {},
  }
  await supervisor.start([spec])
  const child = supervisor.child("runner")
  const wait = new AbortController()
  const ending: Ending = child
    ? await Promise.race([
        child.exited.then((): Ending => "exited"),
        deps.timer
          .sleep(options.timeoutMs, wait.signal)
          .then((): Ending => (wait.signal.aborted ? "exited" : "timedOut")),
        interrupted(deps.interrupt),
      ]).finally(() => wait.abort())
    : "exited"
  const report = await supervisor.stop()
  const output = child?.output() ?? report.problems.join("\n")
  writeFileSync(`${evidenceFolder(reportPath)}.log`, output)
  const status = child?.exitStatus() ?? { code: null, signal: null }
  const leaks = [
    ...supervisor
      .events()
      .flatMap((event) =>
        event.kind === "leaked"
          ? [`left running: pid ${event.pid} ${event.command}`]
          : [],
      ),
    ...report.problems.filter((problem) => /^could not (clean up|stop)/.test(problem)),
  ]
  const broken = [
    ...(ending === "timedOut"
      ? [`timed out after ${options.timeoutMs / 60_000} minutes`]
      : []),
    ...(ending === "interrupted" ? ["interrupted"] : []),
    ...(leaks.length > 0
      ? [`the runner left processes running:\n${leaks.join("\n")}`]
      : []),
  ]
  return {
    code: status.code,
    signal: status.signal,
    report: invocation.writesReport ? readReport(reportPath) : undefined,
    output,
    seconds: (deps.timer.now() - started) / 1000,
    broken: broken.length > 0 ? broken.join("\n") : undefined,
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
      if (deps.interrupt?.aborted) break
      const reportPath = join(evidence, `${each.area}-${invocation.suite}-${index}.json`)
      const outcome = await runInvocation(invocation, reportPath, deps, {
        tag: invocationTag(each.area, index),
        timeoutMs: options.timeoutMinutes * 60_000,
      })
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
  const interrupt = new AbortController()
  const stop = (signal: NodeJS.Signals) => {
    if (interrupt.signal.aborted) return
    process.stderr.write(`eval legacy: ${signal}, stopping the runner\n`)
    interrupt.abort(signal)
  }
  process.on("SIGINT", stop)
  process.on("SIGTERM", stop)
  let cases: readonly LegacyCase[]
  try {
    cases = await runLegacy(options, {
      processes: systemProcesses(),
      timer: realTimer(),
      env,
      repoRoot,
      evalRoot,
      interrupt: interrupt.signal,
    })
  } finally {
    process.off("SIGINT", stop)
    process.off("SIGTERM", stop)
  }
  const xml = junit(cases, "nessa-eval-legacy")
  if (options.out) {
    const path = resolve(options.out)
    mkdirSync(dirname(path), { recursive: true })
    writeFileSync(path, xml)
  } else process.stdout.write(xml)
  if (interrupt.signal.aborted) return interrupt.signal.reason === "SIGINT" ? 130 : 143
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
