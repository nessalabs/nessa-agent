import type {
  Capability,
  ChaosProfile,
  CheckContext,
  CheckResult,
  Story,
  WorldOptions,
  WorldReport,
  WorldShape,
} from "./api.ts"
import { NotReachedError } from "./api.ts"
import { realTimer } from "./time.ts"
import { checkRule, checkScenario } from "./junit.ts"
import { WorldStartError, type OwnedWorld } from "./world.ts"

export type StorySpec = {
  readonly rule: string
  readonly scenario: string
  readonly title?: string
  readonly needs: readonly Capability[]
  readonly world?: WorldShape
}

export function story(
  spec: StorySpec,
  run: (context: CheckContext) => Promise<void>,
): Story {
  const scenario = checkScenario(spec.scenario)
  return {
    kind: "story",
    rule: checkRule(spec.rule),
    scenario,
    title: spec.title ?? scenario.replaceAll("-", " "),
    needs: spec.needs,
    world: spec.world ?? {},
    run,
  }
}

export type StartWorld = (options: WorldOptions) => Promise<OwnedWorld>

export type LateStops = {
  add(stop: Promise<WorldReport>): void
  settle(): Promise<readonly WorldReport[]>
}

export function lateStops(): LateStops {
  const pending = new Set<Promise<WorldReport>>()
  const settled: WorldReport[] = []
  return {
    add(stop) {
      const kept = stop.then(
        (report) => {
          settled.push(report)
          return report
        },
        (error: unknown) => {
          const report: WorldReport = {
            verdict: "fail",
            problems: [`a late world could not stop: ${message(error)}`],
          }
          settled.push(report)
          return report
        },
      )
      pending.add(kept)
      void kept.finally(() => pending.delete(kept))
    },
    async settle() {
      while (pending.size > 0) await Promise.all([...pending])
      return [...settled]
    },
  }
}

export type WorldRun<T> = {
  readonly needs: readonly Capability[]
  readonly shape: WorldShape
  readonly chaos: ChaosProfile
  readonly seed: number
  readonly start: StartWorld
  readonly late: LateStops
  readonly abort?: AbortSignal
  body(context: CheckContext): Promise<T>
}

export class DeadlineError extends Error {}

export function untilAborted<T>(work: Promise<T>, abort?: AbortSignal): Promise<T> {
  if (abort === undefined) return work
  return new Promise<T>((resolve, reject) => {
    const stop = () => reject(new DeadlineError(String(abort.reason)))
    if (abort.aborted) {
      work.catch(() => {})
      stop()
      return
    }
    abort.addEventListener("abort", stop, { once: true })
    work.then(resolve, reject).finally(() => abort.removeEventListener("abort", stop))
  })
}

export type WorldOutcome<T> = {
  readonly result: CheckResult
  readonly value: T | undefined
}

function message(error: unknown): string {
  if (error instanceof DeadlineError) return error.message
  return error instanceof Error ? (error.stack ?? error.message) : String(error)
}

const OWN_STOP_MS = 200

async function ownStop(body: Promise<unknown>): Promise<string | undefined> {
  const settled = await Promise.race([
    body.then(
      () => undefined,
      (error: unknown) =>
        error instanceof DeadlineError
          ? undefined
          : error instanceof Error
            ? `${error.name}: ${error.message}`
            : String(error),
    ),
    realTimer()
      .sleep(OWN_STOP_MS)
      .then(() => undefined),
  ])
  return settled
}

export async function withWorld<T>(run: WorldRun<T>): Promise<WorldOutcome<T>> {
  let world: OwnedWorld
  const starting = run.start({ ...run.shape, needs: run.needs, chaos: run.chaos })
  try {
    world = await untilAborted(starting, run.abort)
  } catch (error) {
    if (error instanceof DeadlineError) {
      run.late.add(
        starting.then(
          (late) => late.stop(),
          (error: unknown): WorldReport =>
            error instanceof WorldStartError
              ? error.report
              : { verdict: "pass", problems: [] },
        ),
      )
      return { result: { status: "failed", message: error.message }, value: undefined }
    }
    if (error instanceof NotReachedError)
      return {
        result: notReachedResult(error),
        value: undefined,
      }
    if (error instanceof WorldStartError)
      return {
        result: {
          status: "failed",
          message: "could not start",
          detail: error.report.problems.join("\n"),
        },
        value: undefined,
      }
    return {
      result: { status: "failed", message: "could not start", detail: message(error) },
      value: undefined,
    }
  }
  const people = Object.fromEntries(
    Object.keys(run.shape.people ?? (world.gateway ? { owner: null } : {})).map(
      (name) => [name, world.person(name)],
    ),
  )
  const context: CheckContext = {
    world,
    people,
    agents: Object.fromEntries(
      Object.keys(run.shape.agents ?? {}).map((name) => [name, world.agent(name)]),
    ),
    seed: run.seed,
    abort: run.abort ?? new AbortController().signal,
  }
  let value: T | undefined
  let failure: unknown
  let notReached: NotReachedError | undefined
  let own: string | undefined
  const body = run.body(context)
  try {
    value = await untilAborted(body, run.abort)
  } catch (error) {
    if (error instanceof NotReachedError) notReached = error
    else failure = error
    if (error instanceof DeadlineError) own = await ownStop(body)
  }
  const report = await world.stop()
  if (failure !== undefined)
    return {
      result: {
        status: "failed",
        message: message(failure),
        detail: [own, ...report.problems].filter(Boolean).join("\n") || undefined,
      },
      value,
    }
  if (report.verdict === "fail")
    return {
      result: {
        status: "failed",
        message: "the world failed",
        detail: report.problems.join("\n"),
      },
      value,
    }
  if (notReached !== undefined) return { result: notReachedResult(notReached), value }
  return { result: { status: "passed" }, value }
}

export type ShrinkRun = {
  readonly reruns: number
  readonly tries: number
  readonly source: string
  write?(file: string, text: string): string
}

export type CheckRun = {
  readonly chaos: ChaosProfile
  readonly seed: number
  readonly start: StartWorld
  readonly late: LateStops
  readonly abort?: AbortSignal
  readonly shrink?: ShrinkRun
}

export async function runStory(check: Story, options: CheckRun): Promise<CheckResult> {
  const outcome = await withWorld({
    needs: check.needs,
    shape: check.world,
    chaos: options.chaos,
    seed: options.seed,
    start: options.start,
    late: options.late,
    abort: options.abort,
    body: (context) => check.run(context),
  })
  return outcome.result
}

function notReachedResult(error: NotReachedError) {
  return error.reason === undefined
    ? { status: "notReached" as const, missing: error.missing }
    : { status: "notReached" as const, missing: error.missing, reason: error.reason }
}
