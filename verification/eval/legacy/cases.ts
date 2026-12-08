import type { CheckResult, LegacyCase } from "../src/api.ts"
import {
  CHAOS_RUNNERS,
  legacySuite,
  PAIR_RUNNER,
  STRESS_RUNNER,
  type ChaosRunner,
  type LegacySuite,
} from "../src/layout.ts"
import type { LegacyList } from "./lists.ts"

export const COULD_NOT_RUN = 2

export type Invocation = {
  readonly suite: LegacySuite
  readonly names: readonly string[]
  readonly command: string
  readonly args: readonly string[]
  readonly writesReport: boolean
  readonly takesEvidence: boolean
}

export type Outcome = {
  readonly code: number | null
  readonly signal: string | null
  readonly report: unknown
  readonly output: string
  readonly seconds: number
  readonly broken?: string
}

const OUTPUT_TAIL = 4_000

function tail(text: string): string {
  return text.length > OUTPUT_TAIL ? text.slice(-OUTPUT_TAIL) : text
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}

function lines(value: unknown): readonly string[] {
  return Array.isArray(value)
    ? value.filter((each): each is string => typeof each === "string")
    : []
}

export function stressInvocations(
  list: LegacyList,
  chosen: (name: string) => boolean,
): readonly Invocation[] {
  const groups = new Map<string, string[]>()
  for (const kind of list.stress) {
    if (!chosen(kind)) continue
    const key = JSON.stringify(list.stressArgs[kind] ?? [])
    groups.set(key, [...(groups.get(key) ?? []), kind])
  }
  return [...groups].map(([key, kinds]) => ({
    suite: legacySuite("stress"),
    names: kinds,
    command: process.execPath,
    args: [STRESS_RUNNER, "--only", kinds.join(","), ...(JSON.parse(key) as string[])],
    writesReport: true,
    takesEvidence: true,
  }))
}

export function pairInvocations(
  list: LegacyList,
  chosen: (name: string) => boolean,
): readonly Invocation[] {
  const kinds = list.pair.filter(chosen)
  if (kinds.length === 0) return []
  return [
    {
      suite: legacySuite("pair"),
      names: kinds,
      command: process.execPath,
      args: [PAIR_RUNNER, "--only", kinds.join(",")],
      writesReport: true,
      takesEvidence: false,
    },
  ]
}

export function chaosInvocations(
  list: LegacyList,
  chosen: (name: string) => boolean,
): readonly Invocation[] {
  return list.chaos.filter(chosen).map((runner: ChaosRunner) => ({
    suite: legacySuite("chaos"),
    names: [runner],
    command: process.execPath,
    args:
      runner === "enterprise" && list.chaosActions.length > 0
        ? [CHAOS_RUNNERS[runner].path, "--only", list.chaosActions.join(",")]
        : [CHAOS_RUNNERS[runner].path],
    writesReport: CHAOS_RUNNERS[runner].writesReport,
    takesEvidence: CHAOS_RUNNERS[runner].takesEvidence,
  }))
}

export function checkCommand(path: string): {
  readonly command: string
  readonly args: readonly string[]
} {
  if (path.endsWith(".test.mjs"))
    return { command: process.execPath, args: ["--test", path] }
  if (path.endsWith(".ts") || (path.startsWith("scripts/") && path.endsWith(".mjs")))
    return { command: process.execPath, args: ["--import", "tsx", path] }
  if (path.endsWith(".mjs")) return { command: process.execPath, args: [path] }
  if (path.endsWith(".sh")) return { command: "bash", args: [path] }
  if (path.endsWith(".py")) return { command: "python3", args: ["-m", "pytest", path] }
  if (path.endsWith(".swift")) return { command: "swift", args: [path] }
  throw new Error(`no command runs ${path}`)
}

export function checkInvocations(
  list: LegacyList,
  chosen: (name: string) => boolean,
): readonly Invocation[] {
  return list.checks.filter(chosen).map((path) => ({
    suite: legacySuite("checks"),
    names: [path],
    ...checkCommand(path),
    writesReport: false,
    takesEvidence: false,
  }))
}

export function invocations(
  list: LegacyList,
  kinds: ReadonlySet<string>,
  chosen: (name: string) => boolean,
): readonly Invocation[] {
  return [
    ...(kinds.has("stress") ? stressInvocations(list, chosen) : []),
    ...(kinds.has("pair") ? pairInvocations(list, chosen) : []),
    ...(kinds.has("chaos") ? chaosInvocations(list, chosen) : []),
    ...(kinds.has("checks") ? checkInvocations(list, chosen) : []),
  ]
}

function exitResult(outcome: Outcome): CheckResult {
  if (outcome.code === 0) return { status: "passed" }
  if (outcome.code === COULD_NOT_RUN)
    return { status: "unknown", reason: "could not run" }
  if (outcome.signal !== null)
    return {
      status: "failed",
      message: `killed by ${outcome.signal}`,
      detail: tail(outcome.output),
    }
  if (outcome.code === null)
    return {
      status: "unknown",
      reason: `could not start: ${tail(outcome.output).trim()}`,
    }
  return {
    status: "failed",
    message: `exited ${outcome.code}`,
    detail: tail(outcome.output),
  }
}

const STEP_NAME = /^\d{3,} (\S+)(?: .*)?$/

type StressEntry = {
  readonly name: string
  readonly ok: boolean
  readonly failures: readonly string[]
  readonly error: string | undefined
  readonly cannotRun: boolean
  readonly skipped: string | undefined
}

function skippedReason(entry: Record<string, unknown>): string | undefined {
  if (!entry.skipped) return undefined
  if (typeof entry.skipped === "string") return entry.skipped
  return typeof entry.name === "string" ? entry.name : "no reason given"
}

const notRun = (entry: StressEntry) => entry.cannotRun || entry.skipped !== undefined

function notRunReason(entries: readonly StressEntry[]): string {
  const cannot = entries.filter((entry) => entry.cannotRun)
  const skipped = entries.filter((entry) => !entry.cannotRun)
  return [
    ...(cannot.length > 0
      ? [`could not run: ${cannot.map((entry) => entry.error ?? entry.name).join("; ")}`]
      : []),
    ...(skipped.length > 0
      ? [`skipped: ${skipped.map((entry) => entry.skipped).join("; ")}`]
      : []),
  ].join("; ")
}

function stressEntries(report: unknown): readonly StressEntry[] | undefined {
  if (!isObject(report) || !Array.isArray(report.results)) return undefined
  return report.results.filter(isObject).map((entry) => ({
    name: typeof entry.name === "string" ? entry.name : "",
    ok: entry.ok === true,
    failures: lines(entry.failures),
    error: typeof entry.error === "string" ? entry.error : undefined,
    cannotRun: entry.cannotRun === true,
    skipped: skippedReason(entry),
  }))
}

export function stressResults(
  kinds: readonly string[],
  outcome: Outcome,
): ReadonlyMap<string, CheckResult> {
  const results = new Map<string, CheckResult>()
  const entries = stressEntries(outcome.report)
  if (!entries) {
    const whole =
      outcome.code === 0
        ? { status: "failed" as const, message: "the stress runner wrote no report" }
        : exitResult(outcome)
    for (const kind of kinds) results.set(kind, whole)
    return results
  }
  const runWide = entries.filter(
    (entry) => !STEP_NAME.test(entry.name) && !entry.ok && !notRun(entry),
  )
  for (const kind of kinds) {
    const own = entries.filter((entry) => STEP_NAME.exec(entry.name)?.[1] === kind)
    const broke = own.filter((entry) => !entry.ok && !notRun(entry))
    if (broke.length > 0) {
      results.set(kind, {
        status: "failed",
        message: `${broke.length} of ${own.length} did not hold`,
        detail: broke
          .flatMap((entry) => [
            entry.name,
            ...entry.failures,
            ...(entry.error ? [entry.error] : []),
          ])
          .join("\n"),
      })
    } else if (own.length === 0) {
      results.set(
        kind,
        outcome.code === COULD_NOT_RUN
          ? { status: "unknown", reason: "could not run" }
          : {
              status: "failed",
              message: "the stress runner ran no step of this kind",
              detail: tail(outcome.output),
            },
      )
    } else if (own.every(notRun)) {
      results.set(kind, { status: "unknown", reason: notRunReason(own) })
    } else if (runWide.length > 0) {
      results.set(kind, {
        status: "failed",
        message: `the run around it did not hold: ${runWide.map((entry) => entry.name).join(", ")}`,
        detail: runWide
          .flatMap((entry) => [
            entry.name,
            ...entry.failures,
            ...(entry.error ? [entry.error] : []),
          ])
          .join("\n"),
      })
    } else results.set(kind, { status: "passed" })
  }
  return results
}

export function pairResults(
  kinds: readonly string[],
  outcome: Outcome,
): ReadonlyMap<string, CheckResult> {
  const results = new Map<string, CheckResult>()
  const report = isObject(outcome.report) ? outcome.report : undefined
  const steps =
    report && Array.isArray(report.steps) ? report.steps.filter(isObject) : undefined
  const failures = lines(report?.failures)
  for (const kind of kinds) {
    const own = (steps ?? []).filter((step) => step.kind === kind)
    if (!report)
      results.set(
        kind,
        outcome.code === 0
          ? { status: "failed", message: "the pair runner wrote no report" }
          : exitResult(outcome),
      )
    else if (typeof report.notRun === "string")
      results.set(kind, { status: "unknown", reason: `could not run: ${report.notRun}` })
    else if (own.some((step) => step.held !== true))
      results.set(kind, {
        status: "failed",
        message: `${own.filter((step) => step.held !== true).length} of ${own.length} rounds did not hold`,
        detail: failures.join("\n"),
      })
    else if (own.length === 0)
      results.set(
        kind,
        outcome.code === COULD_NOT_RUN
          ? { status: "unknown", reason: "could not run" }
          : {
              status: "failed",
              message: "the pair runner never reached this step",
              detail: failures.join("\n"),
            },
      )
    else results.set(kind, { status: "passed" })
  }
  return results
}

export function wholeResult(outcome: Outcome): CheckResult {
  const result = exitResult(outcome)
  if (result.status !== "failed" || !isObject(outcome.report)) return result
  const failures = lines(outcome.report.failures)
  return failures.length > 0 ? { ...result, detail: failures.join("\n") } : result
}

export function casesOf(
  area: string,
  invocation: Invocation,
  outcome: Outcome,
): readonly LegacyCase[] {
  const results = outcome.broken
    ? new Map<string, CheckResult>(
        invocation.names.map((name) => [
          name,
          {
            status: "failed",
            message: outcome.broken ?? "",
            detail: tail(outcome.output),
          },
        ]),
      )
    : invocation.suite === "LEGACY-stress"
      ? stressResults(invocation.names, outcome)
      : invocation.suite === "LEGACY-pair"
        ? pairResults(invocation.names, outcome)
        : new Map(invocation.names.map((name) => [name, wholeResult(outcome)]))
  const share =
    invocation.names.length > 0 ? outcome.seconds / invocation.names.length : 0
  return invocation.names.map((name) => ({
    suite: invocation.suite,
    classname: `legacy.${area}`,
    title: name,
    seconds: share,
    result: results.get(name) ?? { status: "failed", message: "no result" },
  }))
}

export function placeholderCases(
  list: LegacyList,
  chosen: (name: string) => boolean,
): readonly LegacyCase[] {
  return list.placeholders.filter(chosen).map((kind) => ({
    suite: legacySuite("stress"),
    classname: `legacy.${list.area}`,
    title: kind,
    seconds: 0,
    result: { status: "unknown", reason: "placeholder: not built" },
  }))
}
