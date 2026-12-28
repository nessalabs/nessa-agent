#!/usr/bin/env node
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { isDeepStrictEqual } from "node:util"
import { shrink } from "../../verification/eval/src/shrink.ts"
import { replays } from "./replays/index.mjs"
import { resolveTlcRuntime, simulateTraces } from "./tla-trace.mjs"

const DEFAULT_TRACES = 20
const DEFAULT_DEPTH = 25
const SHRINK_LIMITS = { reruns: 64, tries: 1 }
const USAGE =
  "node scripts/state-docs/replay-models.mjs [--install] [--model=<name|id>]... [--traces=<int>] [--depth=<int>] [--seed=<int>] [--no-controls]"

export function replayTrace(adapter, trace) {
  const { states } = trace
  if (!Array.isArray(states) || states.length === 0) {
    throw new Error(`Trace ${trace.index} for ${adapter.name} has no states`)
  }
  let impl
  try {
    impl = adapter.init(states[0])
  } catch (error) {
    return {
      ok: false,
      failedAt: 0,
      action: "Init",
      error: error instanceof Error ? error.message : String(error),
      actions: ["Init"],
      stepsReplayed: 0,
    }
  }
  const initialActual = adapter.observe(impl)
  const initialExpected = adapter.expect(states[0])
  if (!isDeepStrictEqual(initialActual, initialExpected)) {
    return {
      ok: false,
      failedAt: 0,
      action: "Init",
      expected: initialExpected,
      actual: initialActual,
      actions: ["Init"],
      stepsReplayed: 0,
    }
  }
  const actions = ["Init"]
  const actionField = adapter.actionField ?? "lastAction"
  for (let i = 0; i < states.length - 1; i += 1) {
    const prev = states[i]
    const next = states[i + 1]
    const hasActionTag =
      typeof adapter.stepByAction === "function" &&
      next !== null &&
      typeof next === "object" &&
      Object.hasOwn(next, actionField) &&
      next[actionField] !== undefined &&
      next[actionField] !== null
    let stepped
    let actionName
    try {
      if (hasActionTag) {
        const tag = next[actionField]
        stepped = adapter.stepByAction(tag, prev, next, impl, states, i)
        actionName =
          stepped.action ?? (typeof tag === "string" ? tag : JSON.stringify(tag))
      } else {
        stepped = adapter.step(prev, next, impl, states, i)
        actionName = stepped.action
      }
    } catch (error) {
      return {
        ok: false,
        failedAt: i + 1,
        action: "step-error",
        error: error instanceof Error ? error.message : String(error),
        actions: [...actions, "step-error"],
        stepsReplayed: i + 1,
      }
    }
    impl = stepped.state
    actions.push(actionName)
    const actual = adapter.observe(impl)
    const expected = adapter.expect(next)
    if (!isDeepStrictEqual(actual, expected)) {
      return {
        ok: false,
        failedAt: i + 1,
        action: actionName,
        expected,
        actual,
        actions,
        stepsReplayed: i + 1,
      }
    }
  }
  return {
    ok: true,
    actions,
    stepsReplayed: states.length - 1,
  }
}

function isContinuousPath(initialState, transitions) {
  if (transitions.length === 0) return true
  if (!isDeepStrictEqual(transitions[0].prev, initialState)) return false
  for (let i = 1; i < transitions.length; i += 1) {
    if (!isDeepStrictEqual(transitions[i].prev, transitions[i - 1].next)) {
      return false
    }
  }
  return true
}

function statesFromPath(initialState, transitions) {
  return [initialState, ...transitions.map((edge) => edge.next)]
}

export async function shrinkFailedTrace(adapter, trace, failure) {
  const prefix = trace.states.slice(0, failure.failedAt + 1)
  const initialState = prefix[0]
  const transitions = []
  for (let i = 0; i < prefix.length - 1; i += 1) {
    transitions.push({ prev: prefix[i], next: prefix[i + 1] })
  }
  if (transitions.length === 0) {
    return {
      originalLength: trace.states.length,
      prefixLength: prefix.length,
      shrunkLength: 1,
      shrunkActions: ["Init"],
      reruns: 0,
    }
  }
  const shrunk = await shrink(
    transitions,
    async (candidate) => {
      if (!isContinuousPath(initialState, candidate)) return "missed"
      const outcome = replayTrace(adapter, {
        index: trace.index,
        states: statesFromPath(initialState, candidate),
      })
      return outcome.ok ? "missed" : "reproduced"
    },
    SHRINK_LIMITS,
  )
  const finalStates = statesFromPath(initialState, shrunk.steps)
  const finalOutcome = replayTrace(adapter, {
    index: trace.index,
    states: finalStates,
  })
  return {
    originalLength: trace.states.length,
    prefixLength: prefix.length,
    shrunkLength: finalStates.length,
    shrunkActions: finalOutcome.actions,
    reruns: shrunk.reruns,
  }
}

export async function verifyNegativeControls(adapter, simulation, baselineOutcomes) {
  const baselineByTrace = new Map(baselineOutcomes ?? [])
  const results = []
  for (const control of adapter.negativeControls ?? []) {
    const brokenAdapter = {
      ...adapter,
      ...(control.init ? { init: control.init } : {}),
      ...(control.step ? { step: control.step } : {}),
      ...(control.stepByAction ? { stepByAction: control.stepByAction } : {}),
      ...(control.observe ? { observe: control.observe } : {}),
    }
    let caught = null
    let blocked = null
    for (const trace of simulation.traces) {
      let baseline = baselineByTrace.get(trace.index)
      if (!baseline) {
        baseline = replayTrace(adapter, trace)
        baselineByTrace.set(trace.index, baseline)
      }
      if (!baseline.ok) {
        if (!blocked) {
          blocked = {
            reason: "baseline-failed",
            seed: simulation.seed,
            traceIndex: trace.index,
            failedAt: baseline.failedAt,
            action: baseline.action,
            ...(baseline.error ? { error: baseline.error } : {}),
          }
        }
        continue
      }
      const outcome = replayTrace(brokenAdapter, trace)
      if (!outcome.ok) {
        if (outcome.error) {
          if (!blocked) {
            blocked = {
              reason: "adapter-error",
              seed: simulation.seed,
              traceIndex: trace.index,
              failedAt: outcome.failedAt,
              action: outcome.action,
              error: outcome.error,
            }
          }
          continue
        }
        const shrunk = await shrinkFailedTrace(brokenAdapter, trace, outcome)
        caught = {
          seed: simulation.seed,
          traceIndex: trace.index,
          failedAt: outcome.failedAt,
          action: outcome.action,
          ...(outcome.expected !== undefined ? { expected: outcome.expected } : {}),
          ...(outcome.actual !== undefined ? { actual: outcome.actual } : {}),
          shrunk,
        }
        break
      }
    }
    results.push({
      name: control.name,
      description: control.description,
      caught: caught !== null,
      ...(caught ? { failure: caught } : {}),
      ...(caught === null && blocked ? { blocked } : {}),
    })
  }
  return results
}

export function tracesFor(adapter, asked) {
  return asked ?? adapter.defaultTraces ?? DEFAULT_TRACES
}

export function judgeReplay(adapter, { failure, controls, replayed }) {
  const neverReplayed = (adapter.mustReplay ?? []).filter((name) => !replayed.has(name))
  return {
    ok:
      failure === null &&
      controls.every((entry) => entry.caught) &&
      neverReplayed.length === 0,
    ...(neverReplayed.length > 0 ? { neverReplayed } : {}),
  }
}

export async function verifyModel(
  adapter,
  {
    root,
    runtime,
    seed,
    depth = DEFAULT_DEPTH,
    traces: askedTraces,
    runControls = true,
    signal,
  },
) {
  const effectiveSeed = seed ?? adapter.defaultSeed
  const traces = tracesFor(adapter, askedTraces)
  const simulation = await simulateTraces({
    specPath: join(root, adapter.spec),
    configPath: join(root, adapter.config),
    seed: effectiveSeed,
    depth,
    traces,
    runtime,
    signal,
  })
  let stepsReplayed = 0
  let failure = null
  const replayed = new Set()
  const baselineOutcomes = new Map()
  for (const trace of simulation.traces) {
    const outcome = replayTrace(adapter, trace)
    baselineOutcomes.set(trace.index, outcome)
    stepsReplayed += outcome.stepsReplayed
    for (const action of outcome.actions) replayed.add(action)
    if (!outcome.ok) {
      const shrunk = await shrinkFailedTrace(adapter, trace, outcome)
      failure = {
        seed: effectiveSeed,
        traceIndex: trace.index,
        failedAt: outcome.failedAt,
        action: outcome.action,
        ...(outcome.error ? { error: outcome.error } : {}),
        ...(outcome.expected !== undefined ? { expected: outcome.expected } : {}),
        ...(outcome.actual !== undefined ? { actual: outcome.actual } : {}),
        shrunk,
      }
      break
    }
  }
  const controls = runControls
    ? await verifyNegativeControls(adapter, simulation, baselineOutcomes)
    : []
  return {
    id: adapter.id,
    name: adapter.name,
    spec: adapter.spec,
    config: adapter.config,
    sources: adapter.sources,
    seed: effectiveSeed,
    depth,
    traces: simulation.traces.length,
    stepsReplayed,
    ...judgeReplay(adapter, { failure, controls, replayed }),
    ...(failure ? { failure } : {}),
    controls,
  }
}

function parseCliArgs(argv) {
  const parsed = {
    help: false,
    install: false,
    runControls: true,
    traces: undefined,
    depth: DEFAULT_DEPTH,
    seed: undefined,
    models: new Set(),
  }
  for (const arg of argv) {
    if (arg === "--help") {
      parsed.help = true
      continue
    }
    if (arg === "--install") {
      parsed.install = true
      continue
    }
    if (arg === "--no-controls") {
      parsed.runControls = false
      continue
    }
    const modelMatch = arg.match(/^--model=(.+)$/)
    if (modelMatch) {
      parsed.models.add(modelMatch[1])
      continue
    }
    const tracesMatch = arg.match(/^--traces=(\d+)$/)
    if (tracesMatch) {
      parsed.traces = Number.parseInt(tracesMatch[1], 10)
      continue
    }
    const depthMatch = arg.match(/^--depth=(\d+)$/)
    if (depthMatch) {
      parsed.depth = Number.parseInt(depthMatch[1], 10)
      continue
    }
    const seedMatch = arg.match(/^--seed=(-?\d+)$/)
    if (seedMatch) {
      parsed.seed = Number.parseInt(seedMatch[1], 10)
      continue
    }
    throw new Error(`Unknown argument: ${arg}`)
  }
  return parsed
}

async function main() {
  let args
  try {
    args = parseCliArgs(process.argv.slice(2))
  } catch (error) {
    process.exitCode = 2
    return {
      ok: false,
      error: "invalid-arguments",
      message: error instanceof Error ? error.message : String(error),
      usage: USAGE,
    }
  }
  if (args.help) return { ok: true, usage: USAGE }
  if ((args.traces !== undefined && args.traces < 1) || args.depth < 1) {
    process.exitCode = 2
    return { ok: false, error: "invalid-arguments", usage: USAGE }
  }
  const known = new Set(replays.flatMap((entry) => [entry.name, entry.id]))
  const unknown = [...args.models].filter((name) => !known.has(name))
  if (unknown.length > 0) {
    process.exitCode = 2
    return { ok: false, error: "unknown-models", models: unknown }
  }
  const selected =
    args.models.size === 0
      ? replays
      : replays.filter(
          (entry) => args.models.has(entry.name) || args.models.has(entry.id),
        )

  const abort = new AbortController()
  const cancel = () => abort.abort()
  process.once("SIGINT", cancel)
  process.once("SIGTERM", cancel)

  try {
    const runtime = await resolveTlcRuntime({
      install: args.install,
      signal: abort.signal,
    })
    const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..")
    const results = []
    for (const adapter of selected) {
      process.stderr.write(
        `Replaying ${adapter.name} (seed=${args.seed ?? adapter.defaultSeed}, traces=${tracesFor(adapter, args.traces)}, depth=${args.depth})...\n`,
      )
      const outcome = await verifyModel(adapter, {
        root,
        runtime,
        seed: args.seed,
        depth: args.depth,
        traces: args.traces,
        runControls: args.runControls,
        signal: abort.signal,
      })
      results.push(outcome)
      if (abort.signal.aborted) break
    }
    const ok = results.length === selected.length && results.every((entry) => entry.ok)
    process.exitCode = ok ? 0 : 1
    return {
      ok,
      depth: args.depth,
      models: results,
    }
  } catch (error) {
    process.exitCode = 2
    return {
      ok: false,
      error: "replay-unavailable",
      message: error instanceof Error ? error.message : String(error),
    }
  } finally {
    process.removeListener("SIGINT", cancel)
    process.removeListener("SIGTERM", cancel)
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const result = await main()
  process.stdout.write(`${JSON.stringify(result, null, 2)}\n`)
}
