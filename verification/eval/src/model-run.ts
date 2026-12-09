import type {
  Action,
  ActionOutcome,
  Capability,
  ChaosProfile,
  CheckContext,
  CheckResult,
  Effect,
  Envelope,
  FaultKind,
  Invariant,
  ModelRun,
  RecordSnapshot,
  RuleId,
  Story,
  TraceStep,
  WorldShape,
} from "./api.ts"
import {
  ACTION_SALT,
  FAULT_SALT,
  faultCapability,
  seededRandom,
  stepSeed,
} from "./chaos.ts"
import { realTimer } from "./time.ts"
import { checkRule, checkScenario } from "./junit.ts"
import { basename, dirname, join, relative, sep } from "node:path"
import { fileURLToPath } from "node:url"
import { shrink } from "./shrink.ts"
import { type CheckRun, story, withWorld } from "./story.ts"

export const MAX_ACTION_KINDS = 6

export type ModelRunSpec = {
  readonly name: string
  readonly rules: readonly string[]
  readonly needs: readonly Capability[]
  readonly world?: WorldShape
  readonly actions: readonly Action[]
  readonly invariants: readonly Invariant[]
  readonly atEnd?: readonly Invariant[]
  readonly settle?: (context: CheckContext) => Promise<void>
  readonly envelope: Envelope
  readonly steps?: number
}

export function modelRun(spec: ModelRunSpec): ModelRun {
  const rules = spec.rules.map(checkRule)
  const kinds = new Set(spec.actions.map((action) => action.name))
  if (kinds.size !== spec.actions.length)
    throw new Error(`${spec.name}: two actions share a name`)
  if (kinds.size === 0)
    throw new Error(`${spec.name}: a model run needs at least one action`)
  if (kinds.size > MAX_ACTION_KINDS)
    throw new Error(
      `${spec.name}: ${kinds.size} action kinds, at most ${MAX_ACTION_KINDS}`,
    )
  const invariants = [...spec.invariants, ...(spec.atEnd ?? [])]
  if (invariants.length === 0)
    throw new Error(
      `${spec.name}: a model run needs at least one invariant, or it checks nothing`,
    )
  const names = new Set<string>()
  for (const invariant of invariants) {
    checkScenario(invariant.name)
    if (names.has(invariant.name))
      throw new Error(`${spec.name}: two invariants are named ${invariant.name}`)
    names.add(invariant.name)
    if (!rules.includes(invariant.rule))
      throw new Error(
        `${spec.name}: invariant ${invariant.name} serves ${invariant.rule}, not one of the run's rules`,
      )
    const outside = invariant.faults.filter(
      (fault) => !spec.envelope.faults.includes(fault),
    )
    if (outside.length > 0)
      throw new Error(
        `${spec.name}: invariant ${invariant.name} holds under ${outside.join(", ")}, outside the envelope`,
      )
  }
  const faultNeeds = spec.envelope.faults.map((fault) => faultCapability[fault])
  const effectNeeds: readonly Capability[] = invariants.some(readsEffects)
    ? ["effects.canary"]
    : []
  return {
    kind: "modelRun",
    name: checkScenario(spec.name),
    rules,
    needs: [...new Set([...spec.needs, ...faultNeeds, ...effectNeeds])],
    world: spec.world ?? {},
    actions: spec.actions,
    invariants: spec.invariants,
    atEnd: spec.atEnd ?? [],
    ...(spec.settle ? { settle: spec.settle } : {}),
    envelope: spec.envelope,
    steps: spec.steps ?? 50,
  }
}

export function readsEffects(invariant: Invariant): boolean {
  return invariant.reads?.includes("effects") ?? false
}

export function undeclaredEffects(invariant: Invariant): readonly Effect[] {
  return new Proxy([] as Effect[], {
    get() {
      throw new Error(
        `${invariant.name} reads effects without declaring reads: ["effects"]`,
      )
    },
  })
}

export function controlCaught(
  invariant: Invariant,
  snapshot: RecordSnapshot,
  effects: readonly Effect[],
): boolean {
  if (!invariant.check(snapshot, effects).holds) return false
  return !invariant.check(invariant.control.plant(snapshot), effects).holds
}

export type ShrinkRun = {
  readonly reruns: number
  readonly tries: number
  readonly source: string
  write?(file: string, text: string): string
}

export type ModelFailure = {
  readonly invariant: string
  readonly recorded: readonly TraceStep[]
  readonly result: CheckResult
}

export type Explored = {
  readonly cases: readonly ModelRunCase[]
  readonly failure?: ModelFailure
}

export type ModelRunCase = {
  readonly rule: RuleId
  readonly scenario: string
  readonly title: string
  readonly result: CheckResult
}

type Violation = {
  readonly invariant: Invariant
  readonly step: number
  readonly why: string
}

type Observed = {
  readonly snapshot: RecordSnapshot
  readonly effects: readonly Effect[]
}

type Trace = {
  readonly steps: string[]
  readonly recorded: TraceStep[]
  readonly reached: Map<string, { readonly rule: RuleId; readonly scenario: string }>
  readonly checked: Map<Invariant, Observed>
  violation: Violation | undefined
  stoppedAt: number
}

async function leaderLink(
  context: Pick<CheckContext, "world">,
  links: readonly string[],
): Promise<string | undefined> {
  try {
    const rows = await context.world.records.read<{ slot: string; role: string }>(
      "pair.replicas",
    )
    const leader = rows.find((row) => row.value.role === "leader")
    if (leader === undefined) return undefined
    const name = `link-${leader.value.slot}`
    return links.includes(name) ? name : undefined
  } catch {
    return undefined
  }
}

export async function applyFault(
  fault: FaultKind,
  context: Pick<CheckContext, "world">,
  pick: <T>(items: readonly T[]) => T,
) {
  if (fault === "kill" || fault === "restart") {
    const owned = context.world.faults
    const names = owned.processes()
    if (names.length === 0)
      throw new Error(
        `${fault} was drawn but the world owns no process, so the fault would not be exercised`,
      )
    const name = pick(names)
    await owned.kill(name, "SIGKILL")
    await owned.restart(name)
    return `${fault} ${name}`
  }
  const { faults, clock } = context.world
  switch (fault) {
    case "proxyDelay": {
      const ms = pick([20, 100, 400])
      await faults.proxy.delay(ms)
      return `proxyDelay ${ms}`
    }
    case "proxyStall": {
      const ms = pick([50, 250, 1_000])
      await faults.proxy.stall()
      await realTimer().sleep(ms)
      await faults.proxy.heal()
      return `proxyStall ${ms}`
    }
    case "proxyDrop":
      await faults.proxy.drop()
      await faults.proxy.heal()
      return "proxyDrop"
    case "slowStore": {
      const maxMs = pick([5, 20, 80])
      const seed = pick([1, 2, 3, 5, 8, 13])
      await faults.slowStore.set({ seed, maxMs })
      return `slowStore ${seed} ${maxMs}`
    }
    case "jitter": {
      const maxMs = pick([5, 20, 80])
      const seed = pick([1, 2, 3, 5, 8, 13])
      await faults.jitter.set({ seed, maxMs })
      return `jitter ${seed} ${maxMs}`
    }
    case "clockWarp": {
      const kind = pick(context.world.clock.warps)
      const ms = pick([1_000, 60_000, 3_600_000])
      await clock.warp(kind, ms)
      return `clockWarp ${kind} ${ms}`
    }
    case "partition": {
      const links = faults.processes().filter((name) => name.startsWith("link-"))
      if (links.length === 0)
        throw new Error(
          "partition was drawn but the world has no store link, so the fault would not be exercised",
        )
      const leader = await leaderLink(context, links)
      const name = leader ?? pick(links)
      await faults.kill(name, "SIGKILL")
      return `partition ${name}`
    }
    default:
      throw new Error(
        `${fault} has no driver, though ${faultCapability[fault]} is present`,
      )
  }
}

async function checkAll(
  invariants: readonly Invariant[],
  context: CheckContext,
  step: number,
  trace: Trace,
): Promise<Violation | undefined> {
  const read = invariants.some(readsEffects)
    ? await context.world.effects.all()
    : undefined
  for (const invariant of invariants) {
    const snapshot = await context.world.records.snapshot(invariant.records)
    const effects =
      read !== undefined && readsEffects(invariant) ? read : undeclaredEffects(invariant)
    const verdict = invariant.check(snapshot, effects)
    trace.checked.set(invariant, { snapshot, effects })
    if (!verdict.holds) return { invariant, step, why: verdict.why }
  }
  return undefined
}

type Plan = { readonly explore: ChaosProfile } | { readonly replay: readonly TraceStep[] }

function noteReached(
  run: ModelRun,
  trace: Trace,
  action: Action,
  reached: ActionOutcome | void,
): void {
  for (const each of reached?.reached ?? []) {
    const rule = checkRule(each.rule)
    if (!run.rules.includes(rule))
      throw new Error(`${action.name} reached ${rule}, not one of the run's rules`)
    const scenario = checkScenario(each.scenario)
    trace.reached.set(`${rule}|${scenario}`, { rule, scenario })
  }
}

async function drive(run: ModelRun, context: CheckContext, plan: Plan): Promise<Trace> {
  const trace: Trace = {
    steps: [],
    recorded: [],
    reached: new Map(),
    checked: new Map(),
    violation: undefined,
    stoppedAt: 0,
  }
  const fault = async (kind: FaultKind, seed: number) => {
    trace.recorded.push({ fault: kind, seed })
    trace.steps.push(`fault: ${await applyFault(kind, context, seededRandom(seed).pick)}`)
  }
  const act = async (action: Action, seed: number, step: number) => {
    trace.recorded.push({ action: action.name, seed })
    trace.steps.push(action.name)
    noteReached(run, trace, action, await action.run(context, seededRandom(seed)))
    trace.stoppedAt = step
    trace.violation = await checkAll(run.invariants, context, step, trace)
    if (!trace.violation) trace.stoppedAt = step + 1
  }
  const enabled = () => run.actions.filter((action) => action.enabled?.(context) ?? true)
  if ("explore" in plan) {
    const chooser = seededRandom(context.seed)
    const schedule = plan.explore.schedule(context.seed)
    for (let step = 0; step < run.steps; step += 1) {
      if (context.abort.aborted) return trace
      const drawn = schedule.draw(step, run.envelope.faults)
      if (drawn !== undefined)
        await fault(drawn, stepSeed(context.seed, step, FAULT_SALT))
      if (context.abort.aborted) return trace
      const open = enabled()
      trace.stoppedAt = step
      if (open.length === 0) break
      await act(chooser.pick(open), stepSeed(context.seed, step, ACTION_SALT), step)
      if (trace.violation) return trace
    }
  } else {
    let step = 0
    for (const recorded of plan.replay) {
      if (context.abort.aborted) return trace
      if ("fault" in recorded) {
        await fault(recorded.fault, recorded.seed)
        continue
      }
      const action = enabled().find((each) => each.name === recorded.action)
      if (action === undefined) {
        trace.steps.push(`skipped ${recorded.action}: not enabled`)
        continue
      }
      await act(action, recorded.seed, step)
      step += 1
      if (trace.violation) return trace
    }
  }
  if (context.abort.aborted) return trace
  if (run.settle !== undefined) await run.settle(context)
  if (context.abort.aborted) return trace
  trace.violation = await checkAll(run.atEnd, context, run.steps, trace)
  return trace
}

function listed(steps: readonly string[]): string {
  return steps.map((name, index) => `${index + 1}. ${name}`).join("\n")
}

export function replay(
  run: ModelRun,
  invariant: string,
  steps: readonly TraceStep[],
): Story {
  const broken = [...run.invariants, ...run.atEnd].find((each) => each.name === invariant)
  if (broken === undefined)
    throw new Error(`${run.name} has no invariant named ${invariant}`)
  return story(
    {
      rule: broken.rule,
      scenario: `${invariant}-replayed`,
      title: `${invariant} replayed from ${run.name}`,
      needs: run.needs,
      world: run.world,
    },
    async (context) => {
      const trace = await drive(run, context, { replay: steps })
      const violation = trace.violation
      if (violation === undefined) return
      const other =
        violation.invariant.name === invariant
          ? ""
          : ` (${violation.invariant.rule}, not the replayed ${invariant})`
      throw new Error(
        `${violation.invariant.name}${other} broke at step ${violation.step}: ${violation.why}\ntrace:\n${listed(trace.steps)}`,
      )
    },
  )
}

export async function runModel(
  run: ModelRun,
  options: CheckRun,
): Promise<readonly ModelRunCase[]> {
  return (await exploreModel(run, options)).cases
}

export async function exploreModel(run: ModelRun, options: CheckRun): Promise<Explored> {
  const invariants = [...run.invariants, ...run.atEnd]
  const outcome = await withWorld({
    needs: run.needs,
    shape: run.world,
    chaos: options.chaos,
    seed: options.seed,
    start: options.start,
    late: options.late,
    abort: options.abort,
    body: (context) => drive(run, context, { explore: options.chaos }),
  })
  const suffix = `(model run ${run.name}, seed ${options.seed})`
  const trace = outcome.value
  if (outcome.result.status !== "passed" && trace === undefined) {
    return {
      cases: invariants.map((invariant) => ({
        rule: invariant.rule,
        scenario: invariant.name,
        title: `${invariant.name} ${suffix}`,
        result: outcome.result,
      })),
    }
  }
  const violation = trace?.violation
  const steps = trace?.steps ?? []
  const failedRules = new Set<RuleId>(violation ? [violation.invariant.rule] : [])
  const violated: CheckResult | undefined = violation && {
    status: "failed",
    message: `${violation.invariant.name} broke at step ${violation.step}: ${violation.why}`,
    detail: `trace:\n${listed(steps)}`,
  }
  const worldResult = outcome.result
  const resultFor = (rule: RuleId, invariant?: Invariant): CheckResult => {
    if (worldResult.status !== "passed") return worldResult
    if (invariant && violation?.invariant === invariant && violated) return violated
    if (!invariant && failedRules.has(rule) && violated) return violated
    if (!invariant) return { status: "passed" }
    const last = trace?.checked.get(invariant)
    if (last === undefined)
      return {
        status: "failed",
        message: `never checked: the run stopped at step ${trace?.stoppedAt ?? 0}`,
        detail: `trace:\n${listed(steps)}`,
      }
    if (!controlCaught(invariant, last.snapshot, last.effects))
      return {
        status: "failed",
        message: `control not caught: ${invariant.control.name} planted into the last snapshot still holds`,
      }
    return { status: "passed" }
  }
  const reached = [...(trace?.reached.values() ?? [])].map(({ rule, scenario }) => ({
    rule,
    scenario,
    title: `${scenario} ${suffix}`,
    result: resultFor(rule),
  }))
  const held = invariants.map((invariant) => ({
    rule: invariant.rule,
    scenario: invariant.name,
    title: `${invariant.name} ${suffix}`,
    result: resultFor(invariant.rule, invariant),
  }))
  const cases = [...reached, ...held]
  if (
    violation === undefined ||
    violated === undefined ||
    trace === undefined ||
    worldResult.status !== "passed"
  )
    return { cases }
  return {
    cases,
    failure: {
      invariant: violation.invariant.name,
      recorded: trace.recorded,
      result: violated,
    },
  }
}

export async function shrinkFailure(
  run: ModelRun,
  options: CheckRun,
  explored: Explored,
  limits: ShrinkRun,
): Promise<readonly ModelRunCase[]> {
  const failure = explored.failure
  if (failure === undefined || failure.result.status !== "failed") return explored.cases
  const shrunk = await shrinkTrace(
    run,
    options,
    failure.invariant,
    failure.recorded,
    limits,
  )
  const result: CheckResult = {
    ...failure.result,
    detail: [failure.result.detail ?? "", shrunk].join("\n"),
  }
  return explored.cases.map((each) =>
    each.result === failure.result ? { ...each, result } : each,
  )
}

async function shrinkTrace(
  run: ModelRun,
  options: CheckRun,
  invariant: string,
  recorded: readonly TraceStep[],
  limits: ShrinkRun,
): Promise<string> {
  const rerun = async (candidate: readonly TraceStep[]) => {
    const outcome = await withWorld({
      needs: run.needs,
      shape: run.world,
      chaos: options.chaos,
      seed: options.seed,
      start: options.start,
      late: options.late,
      abort: options.abort,
      body: (context) => drive(run, context, { replay: candidate }),
    })
    return outcome.value?.violation?.invariant.name === invariant
      ? ("reproduced" as const)
      : ("missed" as const)
  }
  const shrunk = await shrink(recorded, rerun, {
    reruns: limits.reruns,
    tries: limits.tries,
    ...(options.abort ? { abort: options.abort } : {}),
  })
  if (!shrunk.reproduced && shrunk.stopped)
    return `not shrunk: stopped after ${shrunk.reruns} replays of the recorded trace, so no story was written`
  if (!shrunk.reproduced)
    return `not shrunk: the recorded trace did not break ${invariant} again in ${shrunk.reruns} replays, so no story was written`
  const how = shrunk.settled
    ? "no single step can go"
    : `stopped after ${shrunk.reruns} reruns, not settled`
  const shown = shrunk.steps.map((step) =>
    "fault" in step ? `fault: ${step.fault}` : step.action,
  )
  const lines = [
    `shrunk to ${shrunk.steps.length} of ${recorded.length} steps (${how}):`,
    listed(shown),
  ]
  if (limits.write !== undefined) {
    const name = `${run.name}-${invariant}-${options.seed}.ts`
    try {
      const file = limits.write(name, storyFile(limits.source, invariant, shrunk.steps))
      lines.push(`story: ${file} (save it beside ${limits.source} to keep it as a check)`)
    } catch (error) {
      lines.push(`story ${name} not written: ${String(error)}`)
    }
  }
  return lines.join("\n")
}

export function storyFile(
  source: string,
  invariant: string,
  steps: readonly TraceStep[],
): string {
  const from = dirname(source)
  const index = relative(from, join(EVAL_SRC, "index.ts")).replaceAll(sep, "/")
  const own = `./${basename(source)}`
  const listedSteps = steps.map((step) =>
    "fault" in step
      ? `  { fault: ${JSON.stringify(step.fault)}, seed: ${step.seed} },`
      : `  { action: ${JSON.stringify(step.action)}, seed: ${step.seed} },`,
  )
  return [
    `import { replay, type TraceStep } from "${index.startsWith(".") ? index : `./${index}`}"`,
    `import run from "${own}"`,
    "",
    `const invariant = ${JSON.stringify(invariant)}`,
    "",
    ...(listedSteps.length === 0
      ? ["const steps: readonly TraceStep[] = []"]
      : ["const steps: readonly TraceStep[] = [", ...listedSteps, "]"]),
    "",
    "export default replay(run, invariant, steps)",
    "",
  ].join("\n")
}

const EVAL_SRC = dirname(fileURLToPath(import.meta.url))
