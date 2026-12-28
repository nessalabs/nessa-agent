import assert from "node:assert/strict"
import { execFile } from "node:child_process"
import { existsSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { promisify } from "node:util"
import {
  judgeReplay,
  replayTrace,
  shrinkFailedTrace,
  tracesFor,
  verifyNegativeControls,
} from "./replay-models.mjs"
import { REPLAY_SOURCES, replays } from "./replays/index.mjs"
import { artifactThreadWorkingReplay } from "./replays/artifact-thread-working.mjs"
import { changeGuideViewReplay } from "./replays/change-guide-view.mjs"
import { chatDetailsCardReplay } from "./replays/chat-details-card.mjs"
import { decisionReadsReplay } from "./replays/decision-reads.mjs"
import { desktopFailureToastsReplay } from "./replays/desktop-failure-toasts.mjs"
import { githubSheetReplay } from "./replays/github-sheet.mjs"
import { issuesMovesReplay } from "./replays/issues-moves.mjs"
import { mcpAppViewLifecycleReplay } from "./replays/mcp-app-view-lifecycle.mjs"
import { orgOfferKeeperReplay } from "./replays/org-offer-keeper.mjs"
import { outsideAppKeysReplay } from "./replays/outside-app-keys.mjs"
import { providerSlotViewReplay } from "./replays/provider-slot-view.mjs"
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
      return {
        state: { count: next.count },
        action: `fallback:${impl.count}->${next.count}`,
      }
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

test("DesktopFailureToasts replays raise/hold/tick/stale-timer traces and catches broken expiry negative control", async () => {
  const ghost = { last: "none", early: false, held: false }
  const init = { toasts: [], holds: [], raised: 0, timers: [], ghost }
  const s1 = {
    ...init,
    toasts: [{ key: "a", version: 1, left: 1, running: true, ran: 0 }],
    raised: 1,
    timers: [{ key: "a", version: 1, in: 1 }],
    ghost: { ...ghost, last: "a" },
  }
  const s2 = {
    ...s1,
    holds: ["pointer"],
    toasts: [{ key: "a", version: 1, left: 1, running: false, ran: 0 }],
  }
  const s3 = {
    ...s2,
    timers: [{ key: "a", version: 1, in: 0 }],
  }
  const s4 = {
    ...s3,
    timers: [],
  }
  const s5 = {
    ...s4,
    holds: [],
    toasts: [{ key: "a", version: 1, left: 1, running: true, ran: 0 }],
    timers: [{ key: "a", version: 1, in: 1 }],
  }
  const s6 = {
    ...s5,
    toasts: [{ key: "a", version: 1, left: 0, running: true, ran: 1 }],
    timers: [{ key: "a", version: 1, in: 0 }],
  }
  const s7 = {
    ...s6,
    toasts: [],
    timers: [],
    ghost: { ...ghost, last: "none" },
  }
  const trace = { index: 0, states: [init, s1, s2, s3, s4, s5, s6, s7] }
  const passed = replayTrace(desktopFailureToastsReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 7)

  const toSee = {
    ...init,
    toasts: [{ key: "c", version: 1, left: 1, running: true, ran: 0 }],
    raised: 1,
    ghost: { ...ghost, last: "c" },
  }
  const toSeeAndPassing = {
    ...toSee,
    toasts: [...toSee.toasts, { key: "a", version: 2, left: 1, running: true, ran: 0 }],
    raised: 2,
    timers: [{ key: "a", version: 2, in: 1 }],
    ghost: { ...ghost, last: "a" },
  }
  const stays = { index: 1, states: [init, toSee, toSeeAndPassing] }
  assert.equal(replayTrace(desktopFailureToastsReplay, stays).ok, true)

  const controls = await verifyNegativeControls(desktopFailureToastsReplay, {
    seed: 101,
    traces: [trace, stays],
  })
  assert.equal(controls.length, 2)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 101)
  assert.equal(controls[0].failure.action, "Fire:a@1")
  assert.equal(controls[1].caught, true)
  assert.equal(controls[1].failure.action, "Raise:a")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("OutsideAppKeys replays dialog version gating and catches broken version-ignoring negative control", async () => {
  const init = {
    key: { k1: "none", k2: "none" },
    madeBy: { r1: "none", r2: "none" },
    secretOut: { k1: 0, k2: 0 },
    shown: { k1: 0, k2: 0 },
    dialog: { phase: "closed", version: 0, req: "none", key: "none" },
    answers: [],
  }
  const s1 = {
    ...init,
    dialog: { phase: "naming", version: 1, req: "none", key: "none" },
  }
  const s2 = {
    ...s1,
    dialog: { phase: "issuing", version: 1, req: "r1", key: "none" },
  }
  const s3 = {
    ...s2,
    key: { k1: "active", k2: "none" },
    madeBy: { r1: "k1", r2: "none" },
    secretOut: { k1: 1, k2: 0 },
    answers: [{ version: 1, key: "k1", secret: true }],
  }
  const s4 = {
    ...s3,
    dialog: { phase: "closed", version: 2, req: "none", key: "none" },
  }
  const s5 = {
    ...s4,
    dialog: { phase: "naming", version: 3, req: "none", key: "none" },
  }
  const s6 = {
    ...s5,
    dialog: { phase: "issuing", version: 3, req: "r2", key: "none" },
  }
  const s7 = {
    ...s6,
    answers: [],
  }
  const s8 = {
    ...s7,
    key: { k1: "revoked", k2: "none" },
  }
  const trace = { index: 0, states: [init, s1, s2, s3, s4, s5, s6, s7, s8] }
  const passed = replayTrace(outsideAppKeysReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 8)

  const controls = await verifyNegativeControls(outsideAppKeysReplay, {
    seed: 202,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 202)
  assert.equal(controls[0].failure.action, "Answer:k1@v1:secret")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("OrgOfferKeeper replays duplicate-offer cleanup and catches broken duplicate-keeping negative control", async () => {
  const init = {
    shared: ["kai"],
    linked: true,
    offers: [],
    nextId: 1,
    pc: { w1: "idle", w2: "idle" },
    seenWanted: { w1: [], w2: [] },
    seenOffers: { w1: [], w2: [] },
    asked: { w1: true, w2: false },
    changes: 0,
    gen: 0,
    wantsLink: true,
    renewing: { w1: 3, w2: 3 },
    renewals: 0,
  }
  const s1 = {
    ...init,
    pc: { w1: "readO", w2: "idle" },
    seenWanted: { w1: ["kai"], w2: [] },
    asked: { w1: false, w2: false },
    renewals: 1,
  }
  const s2 = {
    ...s1,
    offers: [
      { id: 1, s: "kai" },
      { id: 2, s: "kai" },
    ],
    nextId: 3,
    pc: { w1: "act", w2: "idle" },
    seenOffers: {
      w1: [
        { id: 1, s: "kai" },
        { id: 2, s: "kai" },
      ],
      w2: [],
    },
  }
  const s3 = {
    ...s2,
    offers: [{ id: 1, s: "kai" }],
    pc: { w1: "idle", w2: "idle" },
    seenOffers: { w1: [{ id: 1, s: "kai" }], w2: [] },
    asked: { w1: true, w2: false },
  }
  const trace = { index: 0, states: [init, s1, s2, s3] }
  const passed = replayTrace(orgOfferKeeperReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 3)

  const controls = await verifyNegativeControls(orgOfferKeeperReplay, {
    seed: 303,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 303)
  assert.equal(controls[0].failure.action, "ReadO:w1")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("DecisionReads replays out-of-order read answers and catches stale-overwrite negative control", async () => {
  const none = { 1: "none", 2: "none", 3: "none", 4: "none" }
  const init = { asked: 0, outcome: none, shown: 0, state: "none", returned: none }
  const s1 = {
    ...init,
    asked: 1,
    outcome: { ...none, 1: "pending" },
    state: "reading",
  }
  const s2 = {
    ...s1,
    asked: 2,
    outcome: { ...s1.outcome, 2: "pending" },
    state: "reading",
  }
  const s3 = {
    ...s2,
    outcome: { ...s2.outcome, 2: "answered" },
    returned: { ...s2.returned, 2: "list" },
    shown: 2,
    state: "read",
  }
  const s4 = {
    ...s3,
    outcome: { ...s3.outcome, 1: "answered" },
    returned: { ...s3.returned, 1: "list" },
  }
  const s5 = {
    ...s4,
    asked: 3,
    outcome: { ...s4.outcome, 3: "pending" },
    state: "reading",
  }
  const s6 = {
    ...s5,
    outcome: { ...s5.outcome, 3: "failed" },
    returned: { ...s5.returned, 3: "nothing" },
    state: "failed",
  }
  const trace = { index: 0, states: [init, s1, s2, s3, s4, s5, s6] }
  const passed = replayTrace(decisionReadsReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 6)

  const controls = await verifyNegativeControls(decisionReadsReplay, {
    seed: 404,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 404)
  assert.equal(controls[0].failure.action, "Answer:1")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("ProviderSlotView replays request/fence gating and catches broken stale-answer negative control", async () => {
  const closed = { state: "Closed", req: 0, ver: 0, fence: 0 }
  const init = {
    version: 1,
    fence: 1,
    told: { ver: 1, fence: 1 },
    slot: closed,
    seq: 0,
    reads: [],
    answers: [],
  }
  const s1 = {
    ...init,
    slot: { state: "Loading", req: 1, ver: 0, fence: 1 },
    seq: 1,
    reads: [1],
  }
  const s2 = {
    ...s1,
    reads: [],
    answers: [{ req: 1, ver: 1, fence: 1, page: "page" }],
  }
  const s3 = {
    ...s2,
    version: 2,
  }
  const s4 = {
    ...s3,
    told: { ver: 2, fence: 1 },
    slot: { state: "Loading", req: 2, ver: 0, fence: 1 },
    seq: 2,
    reads: [2],
  }
  const s5 = {
    ...s4,
    answers: [],
  }
  const s6 = {
    ...s5,
    reads: [],
    answers: [{ req: 2, ver: 2, fence: 1, page: "none" }],
  }
  const s7 = {
    ...s6,
    answers: [],
    slot: { state: "Plain", req: 2, ver: 2, fence: 1 },
  }
  const s8 = {
    ...s7,
    fence: 2,
  }
  const s9 = {
    ...s8,
    told: { ver: 2, fence: 2 },
    slot: closed,
  }
  const trace = { index: 0, states: [init, s1, s2, s3, s4, s5, s6, s7, s8, s9] }
  const passed = replayTrace(providerSlotViewReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 9)

  const controls = await verifyNegativeControls(providerSlotViewReplay, {
    seed: 505,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 505)
  assert.equal(controls[0].failure.action, "Deliver:r1:v1@f1")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("GithubSheet replays invalidation and refusal cleanup and catches broken refusal negative control", async () => {
  const closed = {
    open: false,
    phase: "idle",
    has: false,
    at: 0,
    seq: 0,
    inflight: false,
    again: false,
  }
  const init = {
    srvHas: true,
    srvAt: 0,
    asks: [],
    replies: [],
    notice: false,
    win: closed,
    peak: 0,
  }
  const s1 = {
    ...init,
    asks: [1],
    win: { ...closed, open: true, phase: "loading", seq: 1, inflight: true },
  }
  const s2 = {
    ...s1,
    asks: [],
    replies: [{ seq: 1, kind: "read", at: 0 }],
  }
  const s3 = {
    ...s2,
    replies: [],
    win: { ...s2.win, has: true, at: 0, inflight: false, phase: "shown" },
  }
  const s4 = {
    ...s3,
    srvHas: false,
  }
  const s5 = {
    ...s4,
    asks: [2],
    win: { ...s4.win, seq: 2, inflight: true, phase: "revalidating" },
  }
  const s6 = {
    ...s5,
    asks: [],
    replies: [{ seq: 2, kind: "refused", at: 0 }],
  }
  const s7 = {
    ...s6,
    replies: [],
    win: { ...s6.win, has: false, at: 0, inflight: false, phase: "refused" },
  }
  const trace = { index: 0, states: [init, s1, s2, s3, s4, s5, s6, s7] }
  const passed = replayTrace(githubSheetReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 7)

  const controls = await verifyNegativeControls(githubSheetReplay, {
    seed: 606,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 606)
  assert.equal(controls[0].failure.action, "Receive:refused@2")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("AppMount replays widget lifecycle and catches broken early-tell negative control", async () => {
  const init = { phase: "Reading", place: "panel", released: false, told: false }
  const s1 = { ...init, phase: "Proxy" }
  const s2 = { ...s1, phase: "Loading" }
  const s3 = { ...s2, phase: "Initializing" }
  const s4 = { ...s3, phase: "Live", told: true }
  const s5 = { ...s4, phase: "Ending" }
  const s6 = { ...s5, phase: "Gone", released: true }
  const trace = { index: 0, states: [init, s1, s2, s3, s4, s5, s6] }
  const passed = replayTrace(mcpAppViewLifecycleReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 6)

  const controls = await verifyNegativeControls(mcpAppViewLifecycleReplay, {
    seed: 707,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 707)
  assert.equal(controls[0].failure.action, "Initialize")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("IssuesMoves replays board moves with concurrent frames and catches stale-overwrite negative control", async () => {
  const init = {
    ver: { 1: 1, 2: 1 },
    phase: "Live",
    held: { 1: 1, 2: 1 },
    high: { 1: 1, 2: 1 },
    reqs: [],
    overlay: [],
    detail: 1,
    dhigh: 1,
    dreads: [],
  }
  const s1 = {
    ...init,
    reqs: [{ i: 1, base: 1, st: "sent", v: 0 }],
    overlay: [1],
  }
  const s2 = {
    ...s1,
    ver: { 1: 2, 2: 1 },
    reqs: [{ i: 1, base: 1, st: "ok", v: 2 }],
  }
  const s3 = {
    ...s2,
    ver: { 1: 3, 2: 1 },
  }
  const s4 = {
    ...s3,
    held: { 1: 3, 2: 1 },
    high: { 1: 3, 2: 1 },
    dreads: [3],
  }
  const s5 = {
    ...s4,
    reqs: [],
    overlay: [],
  }
  const s6 = {
    ...s5,
    detail: 3,
    dhigh: 3,
    dreads: [],
  }
  const trace = { index: 0, states: [init, s1, s2, s3, s4, s5, s6] }
  const passed = replayTrace(issuesMovesReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 6)

  const controls = await verifyNegativeControls(issuesMovesReplay, {
    seed: 808,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 808)
  assert.equal(controls[0].failure.action, "Answer:1:ok")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("ArtifactThreadWorking replays overlapping asks and catches last-ask-wins negative control", async () => {
  const init = { n: 0, done: [], events: [], known: [], ended: [] }
  const s1 = { ...init, n: 1, events: [{ k: "ask", i: 1 }] }
  const s2 = {
    ...s1,
    n: 2,
    events: [
      { k: "ask", i: 1 },
      { k: "ask", i: 2 },
    ],
  }
  const s3 = {
    ...s2,
    done: [2],
    events: [
      { k: "ask", i: 1 },
      { k: "ask", i: 2 },
      { k: "end", i: 2 },
    ],
  }
  const s4 = {
    ...s3,
    known: [1, 2],
    ended: [2],
  }
  const s5 = {
    ...s4,
    done: [1, 2],
    events: [...s4.events, { k: "end", i: 1 }],
  }
  const s6 = {
    ...s5,
    known: [1, 2],
    ended: [1, 2],
  }
  const trace = { index: 0, states: [init, s1, s2, s3, s4, s5, s6] }
  const passed = replayTrace(artifactThreadWorkingReplay, trace)
  assert.equal(passed.ok, true)
  assert.equal(passed.stepsReplayed, 6)

  const controls = await verifyNegativeControls(artifactThreadWorkingReplay, {
    seed: 909,
    traces: [trace],
  })
  assert.equal(controls.length, 1)
  assert.equal(controls[0].caught, true)
  assert.equal(controls[0].failure.seed, 909)
  assert.equal(controls[0].failure.action, "Resync")
  assert.ok(controls[0].failure.shrunk.shrunkLength <= trace.states.length)
})

test("verifyNegativeControls reports blocked instead of caught when baseline and mutant share an adapter error", async () => {
  const sharedError = "Unmapped synthetic transition"
  const adapter = {
    name: "SyntheticSharedError",
    init: (tla) => ({ v: tla.v }),
    step: (_prev, next) => {
      if (next.v === 99) throw new Error(sharedError)
      return { action: `Set:${next.v}`, state: { v: next.v } }
    },
    observe: (state) => state,
    expect: (tla) => ({ v: tla.v }),
    negativeControls: [
      {
        name: "stale-value",
        description: "Returns stale value instead of next.",
        observe: () => ({ v: -1 }),
      },
    ],
  }
  const failingTrace = { index: 0, states: [{ v: 0 }, { v: 99 }] }
  const blockedOnly = await verifyNegativeControls(adapter, {
    seed: 1,
    traces: [failingTrace],
  })
  assert.equal(blockedOnly.length, 1)
  assert.equal(blockedOnly[0].caught, false)
  assert.equal(blockedOnly[0].failure, undefined)
  assert.equal(blockedOnly[0].blocked.reason, "baseline-failed")
  assert.equal(blockedOnly[0].blocked.traceIndex, 0)
  assert.match(blockedOnly[0].blocked.error, /Unmapped synthetic transition/)

  const passingTrace = { index: 1, states: [{ v: 0 }, { v: 1 }] }
  const caughtOnCleanTrace = await verifyNegativeControls(adapter, {
    seed: 1,
    traces: [failingTrace, passingTrace],
  })
  assert.equal(caughtOnCleanTrace[0].caught, true)
  assert.equal(caughtOnCleanTrace[0].failure.traceIndex, 1)
  assert.equal(caughtOnCleanTrace[0].blocked, undefined)
})

test("a replay fails when it never reaches a step the adapter requires", () => {
  const adapter = { mustReplay: ["sent: lost", "waiting: connected"] }
  const run = { failure: null, controls: [{ caught: true }] }
  assert.deepEqual(
    judgeReplay(adapter, { ...run, replayed: new Set(adapter.mustReplay) }),
    { ok: true },
  )
  assert.deepEqual(judgeReplay(adapter, { ...run, replayed: new Set(["sent: lost"]) }), {
    ok: false,
    neverReplayed: ["waiting: connected"],
  })
  assert.equal(judgeReplay({}, { ...run, replayed: new Set() }).ok, true)
  assert.equal(
    judgeReplay({}, { ...run, controls: [{ caught: false }], replayed: new Set() }).ok,
    false,
  )
  assert.equal(
    judgeReplay({}, { ...run, failure: { failedAt: 1 }, replayed: new Set() }).ok,
    false,
  )
})

test("an adapter's own number of runs is used unless the caller asks for another", () => {
  assert.equal(tracesFor({ defaultTraces: 300 }, undefined), 300)
  assert.equal(tracesFor({ defaultTraces: 300 }, 7), 7)
  assert.equal(tracesFor({}, undefined), 20)
})
