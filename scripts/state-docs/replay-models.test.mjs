import assert from "node:assert/strict"
import { execFile } from "node:child_process"
import { existsSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { promisify } from "node:util"
import {
  replayTrace,
  shrinkFailedTrace,
  verifyNegativeControls,
} from "./replay-models.mjs"
import { REPLAY_SOURCES, replays } from "./replays/index.mjs"
import { changeGuideViewReplay } from "./replays/change-guide-view.mjs"
import { chatDetailsCardReplay } from "./replays/chat-details-card.mjs"
import { retryRowReplay } from "./replays/retry-row.mjs"

const execFileAsync = promisify(execFile)
const here = dirname(fileURLToPath(import.meta.url))
const root = resolve(here, "../..")
const script = join(here, "replay-models.mjs")

async function runCli(args, env = {}) {
  try {
    const { stdout, stderr } = await execFileAsync(process.execPath, [script, ...args], {
      env: { ...process.env, NESSA_DOCS_ROOT: "", TLC_JAR: "", ...env },
    })
    return { code: 0, stdout, stderr }
  } catch (error) {
    return {
      code: error.code ?? 1,
      stdout: error.stdout ?? "",
      stderr: error.stderr ?? "",
    }
  }
}

test("replay registry covers at least three models and stays synced with manifest.mjs", () => {
  assert.ok(replays.length >= 3)
  const ids = new Set()
  const names = new Set()
  const expectedSources = new Set(["verification/eval/src/shrink.ts"])
  for (const entry of replays) {
    assert.ok(!ids.has(entry.id), `duplicate id ${entry.id}`)
    assert.ok(!names.has(entry.name), `duplicate name ${entry.name}`)
    ids.add(entry.id)
    names.add(entry.name)
    assert.ok(existsSync(join(root, entry.spec)), `missing spec ${entry.spec}`)
    assert.ok(existsSync(join(root, entry.config)), `missing config ${entry.config}`)
    assert.ok(entry.sources.length > 0, `${entry.name} lists no sources`)
    for (const source of entry.sources) {
      assert.ok(existsSync(join(root, source)), `missing source ${source}`)
      expectedSources.add(source)
    }
    assert.ok(
      entry.negativeControls.length > 0,
      `${entry.name} defines no negative controls`,
    )
  }
  assert.deepEqual([...REPLAY_SOURCES].sort(), [...expectedSources].sort())
})

test("ChatDetailsCard replays valid traces and catches its broken negative control with shrinking", async () => {
  const base = {
    alive: ["p1", "p2"],
    focus: "p1",
    card: { p1: "closed", p2: "closed" },
    views: [],
    sideChat: false,
    mode: "overview",
    hidden: false,
    chosen: "unset",
    ranInView: false,
  }
  const trace = {
    index: 0,
    states: [
      base,
      { ...base, focus: "p2" },
      { ...base, card: { p1: "opening", p2: "closed" } },
      { ...base, card: { p1: "open", p2: "closed" } },
      { ...base, alive: ["p2"], focus: "p2", card: { p1: "closed", p2: "closed" } },
    ],
  }
  const passed = replayTrace(chatDetailsCardReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 4)

  const controls = await verifyNegativeControls(chatDetailsCardReplay, {
    seed: 123,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 123)
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("ChangeGuideView replays out-of-order guide reads and preserves causal prefix when shrinking", async () => {
  const init = {
    disk: { r1: 0, r2: 0 },
    edits: 0,
    root: "r1",
    shown: { root: "NoRoot", ver: 99 },
    gstore: { r1: 0, r2: 99 },
    gissued: 0,
    gAns: [],
    kept: { seq: 0, root: "NoRoot", ver: 99 },
    guide: { root: "NoRoot", ver: 99 },
    latest: { seq: 0, root: "NoRoot", ver: 99 },
    before: 0,
  }
  const s1 = {
    ...init,
    gissued: 1,
    gAns: [{ seq: 1, root: "r1", ver: 0 }],
  }
  const s2 = {
    ...s1,
    gissued: 2,
    gAns: [
      { seq: 1, root: "r1", ver: 0 },
      { seq: 2, root: "r1", ver: 0 },
    ],
  }
  const s3 = {
    ...s2,
    gAns: [{ seq: 1, root: "r1", ver: 0 }],
    kept: { seq: 2, root: "r1", ver: 0 },
    latest: { seq: 2, root: "r1", ver: 0 },
  }
  const s4 = {
    ...s3,
    gAns: [],
  }
  const trace = { index: 0, states: [init, s1, s2, s3, s4] }
  assert.equal(replayTrace(changeGuideViewReplay, trace).ok, true)

  const controls = await verifyNegativeControls(changeGuideViewReplay, {
    seed: 456,
    traces: [trace],
  })
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 456)
  assert.equal(controls[0].failure.failedAt, 4)
  assert.deepEqual(controls[0].failure.shrunk.shrunkActions, [
    "Init",
    "read:1",
    "read:2",
    "guideRead:2:r1@0",
    "guideRead:1:r1@0",
  ])
})

test("RetryRow replays retry lifecycle and catches broken failed-while-owed negative control", async () => {
  const trace = {
    index: 0,
    states: [
      { tries: ["running"], moved: false, edges: [], spent: false },
      { tries: ["passing"], moved: false, edges: ["settled"], spent: false },
      { tries: ["passing", "running"], moved: false, edges: [], spent: false },
      { tries: ["passing", "completed"], moved: false, edges: ["settled"], spent: false },
    ],
  }
  assert.equal(replayTrace(retryRowReplay, trace).ok, true)

  const controls = await verifyNegativeControls(retryRowReplay, {
    seed: 789,
    traces: [trace],
  })
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 789)
  assert.equal(controls[0].failure.action, "Settle:passing")
})

test("shrinkFailedTrace removes stuttering cycles while preserving state continuity", async () => {
  const broken = {
    ...retryRowReplay,
    observe: retryRowReplay.negativeControls[0].observe,
  }
  const trace = {
    index: 0,
    states: [
      { tries: ["running"], moved: false, edges: [], spent: false },
      { tries: ["running"], moved: false, edges: [], spent: false },
      { tries: ["running"], moved: false, edges: [], spent: false },
      { tries: ["passing"], moved: false, edges: ["settled"], spent: false },
    ],
  }
  const failure = replayTrace(broken, trace)
  assert.equal(failure.ok, false)
  assert.equal(failure.failedAt, 3)
  const shrunk = await shrinkFailedTrace(broken, trace, failure)
  assert.equal(shrunk.shrunkLength, 2)
  assert.deepEqual(shrunk.shrunkActions, ["Init", "Settle:passing"])
})

test("replayTrace reports adapter step exceptions as structured failures", () => {
  const throwingAdapter = {
    ...retryRowReplay,
    step: () => {
      throw new Error("unmapped transition boom")
    },
  }
  const result = replayTrace(throwingAdapter, {
    index: 0,
    states: [
      { tries: ["running"], moved: false, edges: [], spent: false },
      { tries: ["passing"], moved: false, edges: ["settled"], spent: false },
    ],
  })
  assert.equal(result.ok, false)
  assert.equal(result.failedAt, 1)
  assert.equal(result.action, "step-error")
  assert.match(result.error, /unmapped transition boom/)
})

test("replay-models CLI validates arguments, unknown models, and duplicate name+id flags", async () => {
  const help = await runCli(["--help"])
  assert.equal(help.code, 0)
  assert.equal(JSON.parse(help.stdout).ok, true)

  const unknown = await runCli(["--model=NoSuchModel"])
  assert.equal(unknown.code, 2)
  assert.deepEqual(JSON.parse(unknown.stdout).models, ["NoSuchModel"])

  const bothNameAndId = await runCli(["--model=RetryRow", "--model=sdk-retry-row"])
  assert.equal(bothNameAndId.code, 2)
  assert.equal(JSON.parse(bothNameAndId.stdout).error, "replay-unavailable")
})

test("replayTrace dispatches via stepByAction when lastAction is present and falls back to step when absent", async () => {
  const stepCalls = []
  const adapter = {
    name: "ActionTaggedCounter",
    init: (state) => ({ count: state.count }),
    observe: (impl) => ({ count: impl.count }),
    expect: (state) => ({ count: state.count }),
    stepByAction: (action, _prev, _next, impl) => {
      if (action === "Inc") return { state: { count: impl.count + 1 } }
      if (action === "Reset") return { state: { count: 0 }, action: "Reset:explicit" }
      throw new Error(`unexpected action ${action}`)
    },
    step: (_prev, next, impl) => {
      stepCalls.push(next.count)
      return { state: { count: next.count }, action: `fallback:${impl.count}->${next.count}` }
    },
    negativeControls: [
      {
        name: "ignores-reset",
        description: "Reset leaves count unchanged",
        stepByAction: (action, _prev, _next, impl) => {
          if (action === "Inc") return { state: { count: impl.count + 1 } }
          if (action === "Reset") return { state: impl }
          throw new Error(`unexpected action ${action}`)
        },
      },
    ],
  }

  const trace = {
    index: 0,
    states: [
      { count: 0, lastAction: "Init" },
      { count: 1, lastAction: "Inc" },
      { count: 2 },
      { count: 0, lastAction: "Reset" },
    ],
  }

  const passed = replayTrace(adapter, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 3)
  assert.deepEqual(passed.actions, ["Init", "Inc", "fallback:1->2", "Reset:explicit"])
  assert.deepEqual(stepCalls, [2])

  const controls = await verifyNegativeControls(adapter, {
    seed: 99,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.action, "Reset")
  assert.equal(controls[0].failure.failedAt, 3)
})

test("replayTrace respects custom adapter.actionField for action-tagged transitions", () => {
  const adapter = {
    name: "CustomFieldModel",
    actionField: "op",
    init: (state) => ({ value: state.value }),
    observe: (impl) => ({ value: impl.value }),
    expect: (state) => ({ value: state.value }),
    stepByAction: (action, _prev, _next, impl) => {
      if (action.kind === "Add") {
        return { state: { value: impl.value + action.delta } }
      }
      throw new Error(`unknown op ${JSON.stringify(action)}`)
    },
  }

  const result = replayTrace(adapter, {
    index: 0,
    states: [
      { value: 1, op: { kind: "Init" } },
      { value: 4, op: { kind: "Add", delta: 3 } },
    ],
  })

  assert.equal(result.ok, true)
  assert.deepEqual(result.actions, ["Init", JSON.stringify({ kind: "Add", delta: 3 })])
})

