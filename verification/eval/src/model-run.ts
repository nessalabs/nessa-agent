import type {
  Action,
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
  WorldShape,
} from "./api.ts"
import { agentFault } from "./agents.ts"
import { faultCapability, seededRandom } from "./chaos.ts"
import { realTimer } from "./time.ts"
import { checkRule, checkScenario } from "./junit.ts"
import { type CheckRun, withWorld } from "./story.ts"

export const MAX_ACTION_KINDS = 6

export type ModelRunSpec = {
  readonly name: string
  readonly rules: readonly string[]
  readonly needs: readonly Capability[]
  readonly world?: WorldShape
  readonly actions: readonly Action[]
  readonly invariants: readonly Invariant[]
  readonly atEnd?: readonly Invariant[]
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
  readonly reached: Map<string, { readonly rule: RuleId; readonly scenario: string }>
  readonly checked: Map<Invariant, Observed>
  violation: Violation | undefined
  stoppedAt: number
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
  if (fault === "agentCrash" || fault === "agentHang") agentFault(fault)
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

async function drive(
  run: ModelRun,
  context: CheckContext,
  chaos: ChaosProfile,
): Promise<Trace> {
  const random = seededRandom(context.seed)
  const schedule = chaos.schedule(context.seed)
  const trace: Trace = {
    steps: [],
    reached: new Map(),
    checked: new Map(),
    violation: undefined,
    stoppedAt: 0,
  }
  for (let step = 0; step < run.steps; step += 1) {
    if (context.abort.aborted) return trace
    const fault = schedule.draw(step, run.envelope.faults)
    if (fault !== undefined)
      trace.steps.push(`fault: ${await applyFault(fault, context, random.pick)}`)
    if (context.abort.aborted) return trace
    const enabled = run.actions.filter((action) => action.enabled?.(context) ?? true)
    trace.stoppedAt = step
    if (enabled.length === 0) break
    const action = random.pick(enabled)
    trace.steps.push(action.name)
    const outcome = await action.run(context, random)
    for (const reached of outcome?.reached ?? []) {
      const rule = checkRule(reached.rule)
      if (!run.rules.includes(rule))
        throw new Error(`${action.name} reached ${rule}, not one of the run's rules`)
      const scenario = checkScenario(reached.scenario)
      trace.reached.set(`${rule}|${scenario}`, { rule, scenario })
    }
    trace.violation = await checkAll(run.invariants, context, step, trace)
    if (trace.violation) return trace
    trace.stoppedAt = step + 1
  }
  if (context.abort.aborted) return trace
  trace.violation = await checkAll(run.atEnd, context, run.steps, trace)
  return trace
}

export async function runModel(
  run: ModelRun,
  options: CheckRun,
): Promise<readonly ModelRunCase[]> {
  const invariants = [...run.invariants, ...run.atEnd]
  const outcome = await withWorld({
    needs: run.needs,
    shape: run.world,
    chaos: options.chaos,
    seed: options.seed,
    start: options.start,
    late: options.late,
    abort: options.abort,
    body: (context) => drive(run, context, options.chaos),
  })
  const suffix = `(model run ${run.name}, seed ${options.seed})`
  const trace = outcome.value
  if (outcome.result.status !== "passed" && trace === undefined) {
    return invariants.map((invariant) => ({
      rule: invariant.rule,
      scenario: invariant.name,
      title: `${invariant.name} ${suffix}`,
      result: outcome.result,
    }))
  }
  const violation = trace?.violation
  const steps = trace?.steps ?? []
  const failedRules = new Set<RuleId>(violation ? [violation.invariant.rule] : [])
  const violated: CheckResult | undefined = violation && {
    status: "failed",
    message: `${violation.invariant.name} broke at step ${violation.step}: ${violation.why}`,
    detail: `trace:\n${steps.map((name, index) => `${index + 1}. ${name}`).join("\n")}`,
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
        detail: `trace:\n${steps.map((name, index) => `${index + 1}. ${name}`).join("\n")}`,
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
  return [...reached, ...held]
}
