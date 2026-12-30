import assert from "node:assert/strict"
import { join } from "node:path"
import test from "node:test"
import { replayTrace, verifyNegativeControls } from "../replay-models.mjs"
import {
  createCargoExampleBridge,
  createRustBridge,
  resolveCargoExampleBinary,
} from "./rust-bridge.mjs"
import {
  createTerminalRecordReplay,
  expectTerminalRecord,
  inferTerminalRecordAction,
  TERMINAL_RECORD_FIELDS,
  terminalRecordReplay,
} from "./terminal-record.mjs"

const ECHO_DRIVER_SCRIPT = [
  'const fs = require("node:fs");',
  'const lines = fs.readFileSync(0, "utf8").split(/\\r?\\n/).filter((l) => l.trim().length > 0);',
  "let current = null;",
  "let closed = false;",
  "for (const line of lines) {",
  "  const msg = JSON.parse(line);",
  '  if (msg.op === "init") {',
  "    current = msg.state;",
  '    process.stdout.write(JSON.stringify({ ok: true, obs: current }) + "\\n");',
  '  } else if (msg.op === "step") {',
  "    current = msg.next;",
  '    process.stdout.write(JSON.stringify({ ok: true, obs: current }) + "\\n");',
  '  } else if (msg.op === "close") {',
  "    closed = true;",
  "    break;",
  "  } else {",
  '    process.stdout.write(JSON.stringify({ ok: false, error: "unknown op " + msg.op }) + "\\n");',
  "  }",
  "}",
  'if (!closed) { process.stderr.write("missing close"); process.exit(3); }',
].join("\n")

function createNodeDriverBridge(script) {
  return createRustBridge({
    command: process.execPath,
    args: ["-e", script],
  })
}

function baseState(overrides = {}) {
  return {
    step: 0,
    bound: false,
    life: "absent",
    pending: "none",
    audit: "none",
    noted: "none",
    title: "same",
    person: false,
    file: "kept",
    stop: "none",
    shown: "old",
    asked: false,
    accepted: false,
    resume: "on",
    savedTitle: "old",
    ...overrides,
  }
}

test("rust-bridge speaks init/step/close JSON-lines protocol and keeps impl immutable", () => {
  const bridge = createNodeDriverBridge(ECHO_DRIVER_SCRIPT)
  const s0 = baseState()
  const s1 = baseState({ step: 1 })
  const s2 = baseState({ step: 2, bound: true, life: "running" })
  const s2Alt = baseState({ step: 1, noted: "queued" })

  const impl0 = bridge.init(s0)
  assert.deepEqual(bridge.observe(impl0), s0)

  const step1 = bridge.step(impl0, "BeginInventory", s0, s1)
  assert.equal(step1.action, "BeginInventory")
  assert.deepEqual(bridge.observe(step1.state), s1)

  const step2 = bridge.step(step1.state, "FinishInventory", s1, s2)
  assert.deepEqual(bridge.observe(step2.state), s2)

  const branched = bridge.step(step1.state, "NoteExit", s1, s2Alt)
  assert.deepEqual(bridge.observe(branched.state), s2Alt)
  assert.deepEqual(bridge.observe(step2.state), s2)
  assert.equal(impl0.history.length, 1)
  assert.equal(step1.state.history.length, 2)
  assert.equal(step2.state.history.length, 3)
  assert.equal(branched.state.history.length, 3)
})

test("rust-bridge tolerates an optional ok response to close", () => {
  const script = [
    'const fs = require("node:fs");',
    'const lines = fs.readFileSync(0, "utf8").split(/\\r?\\n/).filter((l) => l.trim().length > 0);',
    "for (const line of lines) {",
    "  const msg = JSON.parse(line);",
    '  if (msg.op === "close") {',
    '    process.stdout.write(JSON.stringify({ ok: true }) + "\\n");',
    "  } else {",
    '    process.stdout.write(JSON.stringify({ ok: true, obs: msg.state ?? msg.next }) + "\\n");',
    "  }",
    "}",
  ].join("\n")
  const bridge = createNodeDriverBridge(script)
  const impl = bridge.init({ x: 1 })
  assert.deepEqual(bridge.observe(impl), { x: 1 })
})

test("rust-bridge reports clear errors for missing binary, crashes, driver errors, and bad JSON", () => {
  const missing = createRustBridge({
    command: "/nonexistent/nessa-tlc-replay-binary",
    build: {
      command: "cargo",
      args: ["build", "--quiet", "-p", "nessa-terminal-core", "--example", "tlc_replay"],
      hint: "cargo build --quiet -p nessa-terminal-core --example tlc_replay",
    },
    autoBuild: false,
  })
  assert.throws(
    () => missing.init({ step: 0 }),
    /not found.*cargo build --quiet -p nessa-terminal-core --example tlc_replay/,
  )

  const crashing = createNodeDriverBridge(
    'process.stderr.write("panic: boom"); process.exit(101);',
  )
  assert.throws(() => crashing.init({ step: 0 }), /exited with code 101: panic: boom/)

  const rejecting = createNodeDriverBridge(
    'process.stdout.write(JSON.stringify({ ok: false, error: "bad transition" }) + "\\n");',
  )
  assert.throws(() => rejecting.init({ step: 0 }), /rejected init: bad transition/)

  const malformed = createNodeDriverBridge('process.stdout.write("not-json\\n");')
  assert.throws(() => malformed.init({ step: 0 }), /invalid JSON on line 1/)

  const shortOutput = createNodeDriverBridge("")
  assert.throws(
    () => shortOutput.init({ step: 0 }),
    /returned 0 response line\(s\) for 1 request\(s\)/,
  )

  const missingObs = createNodeDriverBridge(
    'process.stdout.write(JSON.stringify({ ok: true }) + "\\n");',
  )
  assert.throws(() => missingObs.init({ step: 0 }), /missing "obs"/)
})

test("resolveCargoExampleBinary resolves default and custom target directories", () => {
  const suffix = process.platform === "win32" ? ".exe" : ""
  assert.equal(
    resolveCargoExampleBinary({
      root: "/repo",
      example: "tlc_replay",
      targetDir: "",
    }),
    join("/repo", "target", "debug", "examples", `tlc_replay${suffix}`),
  )
  assert.equal(
    resolveCargoExampleBinary({
      root: "/repo",
      example: "tlc_replay",
      profile: "release",
      targetDir: "/cache/target",
    }),
    join("/cache/target", "release", "examples", `tlc_replay${suffix}`),
  )
})

test("terminal-record expect and inferTerminalRecordAction cover transitions", () => {
  const s0 = baseState()
  const projected = expectTerminalRecord({ ...s0, extra: "ignored" })
  assert.deepEqual(Object.keys(projected), TERMINAL_RECORD_FIELDS)
  assert.deepEqual(projected, s0)

  const s1 = baseState({ step: 1 })
  const s2 = baseState({ step: 1, noted: "queued" })
  const s3 = baseState({ step: 2, bound: true, life: "running", noted: "queued" })
  const s4 = baseState({
    step: 2,
    bound: true,
    life: "running",
    noted: "queued",
    pending: "person",
    audit: "person",
    person: true,
  })
  const s5 = baseState({
    step: 2,
    bound: true,
    life: "absent",
    noted: "queued",
    pending: "none",
    audit: "person",
    person: true,
    file: "absent",
    savedTitle: "absent",
    stop: "close",
  })
  const s6 = baseState({
    ...s5,
    noted: "applied",
    life: "ended",
  })

  assert.equal(inferTerminalRecordAction(s0, s1), "BeginInventory")
  assert.equal(inferTerminalRecordAction(s1, s2), "NoteExit")
  assert.equal(inferTerminalRecordAction(s2, s3), "FinishInventory")
  assert.equal(inferTerminalRecordAction(s3, s4), "WriteIntent")
  assert.equal(inferTerminalRecordAction(s4, s5), "SettleClose")
  assert.equal(inferTerminalRecordAction(s5, s6), "ApplySettledExit")

  const running = baseState({ step: 2, bound: true, life: "running" })
  const titleOwed = baseState({
    ...running,
    title: "owed",
    audit: "person",
    savedTitle: "new",
    pending: "title",
  })
  const titleSettled = baseState({
    ...titleOwed,
    title: "same",
    pending: "none",
  })
  const resumeOff = baseState({
    ...titleSettled,
    resume: "off",
    file: "absent",
    savedTitle: "absent",
  })
  const resumeOn = baseState({ ...resumeOff, resume: "on" })
  const asked = baseState({ ...resumeOn, asked: true })
  const accepted = baseState({
    ...resumeOn,
    asked: false,
    shown: "new",
    accepted: true,
  })
  const saved = baseState({
    ...accepted,
    file: "kept",
    savedTitle: "new",
  })

  assert.equal(inferTerminalRecordAction(running, titleOwed), "WriteTitle")
  assert.equal(inferTerminalRecordAction(titleOwed, titleSettled), "SettleTitle")
  assert.equal(inferTerminalRecordAction(titleSettled, resumeOff), "ResumeOff")
  assert.equal(inferTerminalRecordAction(resumeOff, resumeOn), "ResumeOn")
  assert.equal(inferTerminalRecordAction(resumeOn, asked), "AskLive")
  assert.equal(inferTerminalRecordAction(asked, accepted), "AcceptLive")
  assert.equal(inferTerminalRecordAction(accepted, saved), "SaveReport")
  assert.equal(inferTerminalRecordAction(s4, s4), "CloseUnknown")
  assert.equal(inferTerminalRecordAction(titleOwed, titleOwed), "RenameUnknown")
  assert.equal(inferTerminalRecordAction(running, running), "Noop")
})

test("inferTerminalRecordAction distinguishes RefuseLive from AcceptLive", () => {
  const prev = baseState({
    step: 2,
    bound: true,
    life: "running",
    asked: true,
    shown: "old",
    accepted: false,
  })
  const refused = baseState({
    ...prev,
    asked: false,
    shown: "old",
    accepted: false,
  })
  const accepted = baseState({
    ...prev,
    asked: false,
    shown: "new",
    accepted: true,
  })

  assert.equal(inferTerminalRecordAction(prev, refused), "RefuseLive")
  assert.equal(inferTerminalRecordAction(prev, accepted), "AcceptLive")
})

test("terminal-record replays traces via fake echo driver and catches observation drift and negative controls", async () => {
  assert.equal(terminalRecordReplay.id, "desktop-terminal-record")
  assert.equal(terminalRecordReplay.name, "TerminalRecord")

  const bridge = createNodeDriverBridge(ECHO_DRIVER_SCRIPT)
  const adapter = createTerminalRecordReplay({ bridge })

  const s0 = baseState()
  const s1 = baseState({ step: 1 })
  const s2 = baseState({ step: 1, noted: "queued" })
  const s3 = baseState({ step: 2, bound: true, life: "running", noted: "queued" })
  const s4 = baseState({
    step: 2,
    bound: true,
    life: "running",
    noted: "queued",
    pending: "person",
    audit: "person",
    person: true,
  })
  const s5 = baseState({
    step: 2,
    bound: true,
    life: "ended",
    noted: "applied",
    pending: "none",
    audit: "person",
    person: true,
    stop: "exit",
    file: "absent",
    savedTitle: "absent",
  })

  const traceCloseAndExit = { index: 1, states: [s0, s1, s2, s3, s4, s5] }

  const r0 = baseState()
  const r1 = baseState({ step: 1 })
  const r2 = baseState({ step: 2, bound: true, life: "running" })
  const r3 = baseState({
    ...r2,
    resume: "off",
    file: "absent",
    savedTitle: "absent",
  })
  const r4 = baseState({ ...r3, asked: true })
  const r5 = baseState({
    ...r3,
    asked: false,
    shown: "new",
    accepted: true,
  })
  const traceLiveAndResumeOff = { index: 2, states: [r0, r1, r2, r3, r4, r5] }

  const outcome1 = replayTrace(adapter, traceCloseAndExit)
  assert.equal(outcome1.ok, true)
  assert.deepEqual(outcome1.actions, [
    "Init",
    "BeginInventory",
    "NoteExit",
    "FinishInventory",
    "WriteIntent",
    "ApplyExit",
  ])

  const outcome2 = replayTrace(adapter, traceLiveAndResumeOff)
  assert.equal(outcome2.ok, true)
  assert.deepEqual(outcome2.actions, [
    "Init",
    "BeginInventory",
    "FinishInventory",
    "ResumeOff",
    "AskLive",
    "AcceptLive",
  ])

  const controls = await verifyNegativeControls(
    adapter,
    { seed: 167101, traces: [traceCloseAndExit, traceLiveAndResumeOff] },
    [
      [traceCloseAndExit.index, outcome1],
      [traceLiveAndResumeOff.index, outcome2],
    ],
  )
  assert.equal(controls.length, 4)
  for (const control of controls) {
    assert.equal(control.caught, true, `expected control ${control.name} to be caught`)
  }

  const driftingScript = [
    'const fs = require("node:fs");',
    'const lines = fs.readFileSync(0, "utf8").split(/\\r?\\n/).filter((l) => l.trim().length > 0);',
    "for (const line of lines) {",
    "  const msg = JSON.parse(line);",
    '  if (msg.op === "init") {',
    '    process.stdout.write(JSON.stringify({ ok: true, obs: msg.state }) + "\\n");',
    '  } else if (msg.op === "step") {',
    '    const obs = msg.action === "WriteIntent" ? { ...msg.next, audit: "helper" } : msg.next;',
    '    process.stdout.write(JSON.stringify({ ok: true, obs }) + "\\n");',
    '  } else if (msg.op === "close") {',
    "    break;",
    "  }",
    "}",
  ].join("\n")
  const driftingAdapter = createTerminalRecordReplay({
    bridge: createNodeDriverBridge(driftingScript),
  })
  const driftOutcome = replayTrace(driftingAdapter, traceCloseAndExit)
  assert.equal(driftOutcome.ok, false)
  assert.equal(driftOutcome.failedAt, 4)
  assert.equal(driftOutcome.action, "WriteIntent")
  assert.equal(driftOutcome.expected.audit, "person")
  assert.equal(driftOutcome.actual.audit, "helper")
})

test("terminal-record live-replays against the real nessa-terminal-core Rust tlc_replay binary", async () => {
  const s0 = baseState()
  const s1 = baseState({ step: 1 })
  const s2 = baseState({ step: 1, noted: "queued" })
  const s3 = baseState({ step: 2, bound: true, life: "running", noted: "queued" })
  const s4 = baseState({
    ...s3,
    pending: "person",
    audit: "person",
    person: true,
  })
  const s5 = { ...s4 }
  const s6 = baseState({
    ...s5,
    file: "absent",
    savedTitle: "absent",
  })
  const s7 = baseState({
    ...s6,
    life: "absent",
    pending: "none",
    stop: "close",
  })
  const s8 = baseState({
    ...s7,
    noted: "applied",
    life: "ended",
  })
  const closeAndSettledExit = { index: 10, states: [s0, s1, s2, s3, s4, s5, s6, s7, s8] }

  const t0 = baseState()
  const t1 = baseState({ step: 1 })
  const t2 = baseState({ step: 2, bound: true, life: "running" })
  const t3 = baseState({
    ...t2,
    title: "owed",
    audit: "person",
    savedTitle: "new",
    shown: "new",
    accepted: true,
    pending: "title",
  })
  const t4 = { ...t3 }
  const t5 = baseState({
    ...t4,
    title: "same",
    pending: "none",
  })
  const t6 = { ...t5 }
  const t7 = baseState({
    ...t6,
    title: "adopted",
    pending: "title",
  })
  const t8 = baseState({
    ...t7,
    title: "same",
    pending: "none",
  })
  const t9 = baseState({
    ...t8,
    resume: "off",
    file: "absent",
    savedTitle: "absent",
  })
  const t10 = baseState({ ...t9, resume: "on" })
  const t11 = baseState({ ...t10, asked: true })
  const t12 = baseState({ ...t11, asked: false })
  const t13 = baseState({ ...t12, asked: true })
  const t14 = baseState({
    ...t13,
    asked: false,
    shown: "new",
    accepted: true,
  })
  const t15 = baseState({
    ...t14,
    file: "kept",
    savedTitle: "new",
  })
  const t16 = baseState({
    ...t15,
    file: "absent",
    savedTitle: "absent",
  })
  const renameAndResume = {
    index: 11,
    states: [t0, t1, t2, t3, t4, t5, t6, t7, t8, t9, t10, t11, t12, t13, t14, t15, t16],
  }

  const u0 = baseState({ step: 2, bound: true, life: "running" })
  const u1 = baseState({
    ...u0,
    title: "owed",
    audit: "person",
    savedTitle: "new",
    shown: "new",
    accepted: true,
    pending: "title",
  })
  const u2 = baseState({
    ...u1,
    file: "absent",
    savedTitle: "absent",
    pending: "none",
    title: "same",
  })
  const u3 = baseState({
    ...u2,
    file: "kept",
    savedTitle: "new",
  })
  const u4 = baseState({
    ...u3,
    pending: "person",
    person: true,
  })
  const u5 = baseState({
    ...u4,
    pending: "none",
    stop: "refused",
    person: false,
  })
  const clearAndRefuse = { index: 12, states: [u0, u1, u2, u3, u4, u5] }

  const v0 = baseState({
    step: 2,
    bound: true,
    life: "running",
    file: "absent",
    savedTitle: "absent",
  })
  const v1 = baseState({ ...v0, asked: true })
  const v2 = baseState({ ...v1, asked: false, shown: "new", accepted: true })
  const unsavedAsk = { index: 13, states: [v0, v1, v2] }

  const w0 = baseState()
  const w1 = baseState({ ...w0, step: 1 })
  const w2 = baseState({ ...w1, noted: "queued" })
  const w3 = baseState({ ...w2, step: 2, bound: true, life: "running" })
  const w4 = baseState({
    ...w3,
    title: "owed",
    audit: "person",
    savedTitle: "new",
    shown: "new",
    accepted: true,
    pending: "title",
  })
  const w5 = baseState({
    ...w4,
    noted: "applied",
    life: "ended",
    title: "same",
    audit: "helper",
    pending: "none",
    stop: "exit",
    file: "absent",
    savedTitle: "absent",
  })
  const renameThenExit = { index: 14, states: [w0, w1, w2, w3, w4, w5] }

  const x5 = baseState({
    ...w4,
    pending: "person",
    audit: "person",
    person: true,
  })
  const x6 = baseState({
    ...x5,
    noted: "applied",
    life: "ended",
    title: "same",
    audit: "person",
    pending: "none",
    stop: "exit",
    file: "absent",
    savedTitle: "absent",
  })
  const renameCloseThenExit = { index: 15, states: [w0, w1, w2, w3, w4, x5, x6] }

  const out1 = replayTrace(terminalRecordReplay, closeAndSettledExit)
  assert.equal(out1.ok, true, JSON.stringify(out1))
  assert.deepEqual(out1.actions, [
    "Init",
    "BeginInventory",
    "NoteExit",
    "FinishInventory",
    "WriteIntent",
    "CloseUnknown",
    "ClearResume",
    "SettleClose",
    "ApplySettledExit",
  ])

  const out2 = replayTrace(terminalRecordReplay, renameAndResume)
  assert.equal(out2.ok, true, JSON.stringify(out2))
  assert.deepEqual(out2.actions, [
    "Init",
    "BeginInventory",
    "FinishInventory",
    "WriteTitle",
    "RenameUnknown",
    "SettleTitle",
    "Noop",
    "Adopt",
    "SettleAdopted",
    "ResumeOff",
    "ResumeOn",
    "AskLive",
    "RefuseLive",
    "AskLive",
    "RefuseLive",
    "SaveReport",
    "ClearResume",
  ])

  const out3 = replayTrace(terminalRecordReplay, clearAndRefuse)
  assert.equal(out3.ok, true, JSON.stringify(out3))
  assert.deepEqual(out3.actions, [
    "Init",
    "WriteTitle",
    "ClearResumeTitle",
    "SaveReport",
    "WriteIntent",
    "RefuseClose",
  ])

  const out4 = replayTrace(terminalRecordReplay, unsavedAsk)
  assert.equal(out4.ok, true, JSON.stringify(out4))
  assert.deepEqual(out4.actions, ["Init", "AskLive", "AcceptLive"])

  const out5 = replayTrace(terminalRecordReplay, renameThenExit)
  assert.equal(out5.ok, true, JSON.stringify(out5))
  assert.deepEqual(out5.actions, [
    "Init",
    "BeginInventory",
    "NoteExit",
    "FinishInventory",
    "WriteTitle",
    "ApplyExit",
  ])

  const out6 = replayTrace(terminalRecordReplay, renameCloseThenExit)
  assert.equal(out6.ok, true, JSON.stringify(out6))
  assert.deepEqual(out6.actions, [
    "Init",
    "BeginInventory",
    "NoteExit",
    "FinishInventory",
    "WriteTitle",
    "WriteIntent",
    "ApplyExit",
  ])

  const controls = await verifyNegativeControls(
    terminalRecordReplay,
    { seed: 167101, traces: [closeAndSettledExit, renameAndResume, unsavedAsk] },
    [
      [closeAndSettledExit.index, out1],
      [renameAndResume.index, out2],
      [unsavedAsk.index, out4],
    ],
  )
  assert.equal(controls.length, 4)
  for (const control of controls) {
    assert.equal(control.caught, true, `expected control ${control.name} to be caught`)
  }
})

test("createCargoExampleBridge defers resolveTargetDir until init is called", () => {
  let resolveCalls = 0
  const bridge = createCargoExampleBridge({
    root: "/nonexistent-repo",
    packageName: "nessa-terminal-core",
    example: "tlc_replay",
    autoBuild: false,
    resolveTargetDir: () => {
      resolveCalls += 1
      return "/nonexistent-repo/target"
    },
  })

  assert.equal(resolveCalls, 0)
  assert.throws(() => bridge.init(baseState()), /not found/)
  assert.equal(resolveCalls, 1)
  assert.throws(() => bridge.init(baseState()), /not found/)
  assert.equal(resolveCalls, 1)
})

test("tlc_replay derives shown from core row title and ShowTitle across AskLive and AcceptLive", () => {
  const initial = baseState({
    step: 2,
    bound: true,
    life: "running",
    file: "absent",
    savedTitle: "absent",
    shown: "old",
    asked: false,
    accepted: false,
  })
  const asked = baseState({
    ...initial,
    asked: true,
    shown: "old",
    accepted: false,
  })
  const accepted = baseState({
    ...initial,
    asked: false,
    shown: "new",
    accepted: true,
  })

  const impl0 = terminalRecordReplay.init(initial)
  assert.equal(terminalRecordReplay.observe(impl0).shown, "old")

  const stepAsk = terminalRecordReplay.step(initial, asked, impl0)
  assert.equal(stepAsk.action, "AskLive")
  const askObs = terminalRecordReplay.observe(stepAsk.state)
  assert.equal(askObs.asked, true)
  assert.equal(askObs.accepted, false)
  assert.equal(askObs.shown, "old")

  const stepAccept = terminalRecordReplay.step(asked, accepted, stepAsk.state)
  assert.equal(stepAccept.action, "AcceptLive")
  const acceptObs = terminalRecordReplay.observe(stepAccept.state)
  assert.equal(acceptObs.asked, false)
  assert.equal(acceptObs.accepted, true)
  assert.equal(acceptObs.shown, "new")
})
