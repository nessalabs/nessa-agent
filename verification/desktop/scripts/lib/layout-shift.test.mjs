import assert from "node:assert/strict"
import { test } from "node:test"

import { Script, createContext } from "node:vm"

import { JSDOM } from "jsdom"

import {
  SLOW_4G,
  approxShiftValue,
  cannotMeasure,
  classifyRun,
  controlMoves,
  exitStatus,
  keepSampledMove,
  pageScript,
  interactiveMoves,
  isExpected,
  markExpected,
  msUntilLengthChange,
  observeShifts,
  rememberRemoval,
  sessionScore,
  stampedRegion,
} from "./layout-shift.mjs"

const source = (over = {}) => ({
  node: "button",
  interactive: true,
  inRegion: true,
  region: ".settings",
  from: { x: 0, y: 0, w: 40, h: 20 },
  to: { x: 0, y: 12, w: 40, h: 20 },
  ...over,
})

const shift = (over = {}) => ({
  t: 1000,
  value: 0.05,
  afterInput: false,
  sources: [source()],
  ...over,
})

test("the session score drops a gap over a second and a window over five seconds", () => {
  const gapped = [
    { t: 0, value: 0.04, expected: false },
    { t: 400, value: 0.04, expected: false },
    { t: 1500, value: 0.2, expected: false },
    { t: 7000, value: 0.01, expected: false },
  ]
  assert.equal(sessionScore(gapped), 0.2)
  const spanned = [0, 900, 1800, 2700, 3600, 4500, 5400].map((t) => ({
    t,
    value: 0.01,
    expected: false,
  }))
  assert.equal(sessionScore(spanned), 0.06)
})

test("an expected shift is outside the score", () => {
  assert.equal(
    sessionScore([
      { t: 0, value: 0.4, expected: true },
      { t: 100, value: 0.05, expected: false },
    ]),
    0.05,
  )
})

test("a click pardons its region for 500 ms and nothing after that", () => {
  const steps = [{ at: 1000, until: 4000, region: ".settings", streaming: false }]
  assert.equal(isExpected(shift({ t: 1400 }), steps), true)
  assert.equal(isExpected(shift({ t: 1600 }), steps), false)
  assert.equal(
    isExpected(shift({ t: 1200, sources: [source({ inRegion: false })] }), steps),
    false,
  )
})

test("streaming pardons the named region past 500 ms and not a neighbor", () => {
  const steps = [{ at: 0, until: 5000, region: ".workspace-transcript", streaming: true }]
  const inside = shift({
    t: 1600,
    sources: [source({ region: ".workspace-transcript" })],
  })
  const beside = shift({
    t: 1600,
    sources: [
      source({ region: ".workspace-transcript" }),
      source({ node: "textarea", region: ".workspace-transcript", inRegion: false }),
    ],
  })
  assert.equal(isExpected(inside, steps), true)
  assert.equal(isExpected(beside, steps), false)
})

test("a detached row counts only when removal stamped the step's region", () => {
  const steps = [
    {
      at: 0,
      until: 2000,
      region: ".workspace-overview-layer, .workspace-content",
      streaming: true,
    },
  ]
  const region = ".workspace-overview-layer, .workspace-content"
  const stamped = source({
    inRegion: true,
    region,
    to: { x: 0, y: 0, w: 0, h: 0 },
  })
  assert.equal(isExpected(shift({ t: 800, sources: [stamped] }), steps), true)
  const sidebar = source({
    inRegion: false,
    region: "",
    to: { x: 0, y: 0, w: 0, h: 0 },
  })
  assert.equal(isExpected(shift({ t: 800, sources: [sidebar] }), steps), false)
})

test("an empty region and recent input pardon nothing", () => {
  const steps = [{ at: 0, until: 50_000, region: "", streaming: false }]
  assert.equal(isExpected(shift({ t: 100, afterInput: true }), steps), false)
  assert.equal(isExpected(shift({ t: 100, afterInput: true }), []), false)
})

test("a stamped region from another step does not match", () => {
  const steps = [{ at: 0, until: 500, region: ".settings", streaming: false }]
  assert.equal(
    isExpected(
      shift({ t: 200, sources: [source({ region: ".agents-overview" })] }),
      steps,
    ),
    false,
  )
})

test("the move limit catches a small score that still moves a button", () => {
  const [marked] = markExpected([shift({ t: 0, value: 0.001 })], [])
  const moves = interactiveMoves([marked], 8)
  assert.equal(moves.length, 1)
  assert.equal(exitStatus([{ unexpectedCls: 0.001, moves, cannotRun: false }], 0.1), 1)
})

test("exit 2 is a page that could not be measured when the score held", () => {
  assert.equal(exitStatus([{ unexpectedCls: 0, moves: [], cannotRun: true }], 0.1), 2)
  assert.equal(exitStatus([{ unexpectedCls: 0, moves: [], cannotRun: false }], 0.1), 0)
  assert.equal(exitStatus([], 0.1), 2)
})

test("length changes of the live clock are the waits", () => {
  assert.equal(msUntilLengthChange("8s"), 2500)
  assert.equal(msUntilLengthChange("9s"), 1500)
  assert.equal(msUntilLengthChange("38s"), 22500)
  assert.equal(msUntilLengthChange("1m 9s"), 1500)
  assert.equal(msUntilLengthChange("1m 20s"), 40500)
  assert.equal(msUntilLengthChange("soon"), 50_000)
})

test("the WebKit approximation is impact times distance", () => {
  const value = approxShiftValue(
    { x: 0, y: 0, w: 100, h: 100 },
    { x: 0, y: 50, w: 100, h: 100 },
    { w: 1000, h: 1000 },
  )
  assert.equal(Number(value.toFixed(4)), 0.0005)
})

test("Slow 4G keeps the latency the check throttles to", () => {
  assert.equal(SLOW_4G.latency, 562.5)
  assert.ok(SLOW_4G.downloadThroughput > 0)
})

test("removal stamps the subtree that was inside the region and not a sidebar control", () => {
  const dom = new JSDOM(
    `<div class="workspace-content"><ul><li id="row"><button id="inside"></button></li></ul></div><aside class="sidebar"><button id="side"></button></aside>`,
  )
  const doc = dom.window.document
  const region = ".workspace-overview-layer, .workspace-content"
  const row = doc.getElementById("row")
  const list = row.parentElement
  list.removeChild(row)
  rememberRemoval(row, list, region)
  assert.equal(stampedRegion(row, region).inRegion, true)
  assert.equal(stampedRegion(doc.getElementById("inside"), region).region, region)
  const side = doc.getElementById("side")
  const aside = side.parentElement
  aside.removeChild(side)
  rememberRemoval(side, aside, region)
  assert.equal(stampedRegion(side, region).inRegion, false)
})

test("Chromium's move limit reads sampled controls and its score reads layout entries", () => {
  const layout = [
    {
      t: 10,
      value: 0.0048,
      sources: [
        {
          node: "section",
          interactive: false,
          inRegion: false,
          region: "",
          from: { x: 0, y: 172, w: 312, h: 728 },
          to: { x: 0, y: 136, w: 312, h: 764 },
        },
      ],
    },
  ]
  const sampled = [
    {
      t: 10,
      value: 0,
      sources: [
        {
          node: "button",
          interactive: true,
          inRegion: false,
          region: "",
          from: { x: 0, y: 172, w: 32, h: 32 },
          to: { x: 0, y: 136, w: 32, h: 32 },
        },
      ],
    },
  ]
  const chromium = classifyRun("chromium", layout, sampled, [])
  assert.equal(chromium.scored[0].value, 0.0048)
  assert.equal(interactiveMoves(chromium.sampled, 8).length, 1)
  assert.equal(interactiveMoves(chromium.scored, 8).length, 0)
  const webkit = classifyRun("webkit", sampled, sampled, [])
  assert.equal(webkit.scored[0].sources[0].node, "button")
  assert.equal(interactiveMoves(webkit.sampled, 8).length, 1)
})

test("Chromium counts a control move only beside an unexpected layout entry", () => {
  const button = {
    t: 100,
    sources: [
      {
        node: "button",
        interactive: true,
        from: { x: 0, y: 0, w: 20, h: 20 },
        to: { x: 0, y: 23, w: 20, h: 20 },
      },
    ],
  }
  const layout = [{ t: 100, value: 0.0048, expected: false }]
  assert.equal(controlMoves("chromium", [button], layout, 8).length, 1)
  assert.equal(controlMoves("chromium", [button], [], 8).length, 0)
  assert.equal(
    controlMoves("chromium", [button], [{ t: 100, value: 0.2, expected: true }], 8)
      .length,
    0,
  )
  assert.equal(controlMoves("webkit", [button], [], 8).length, 1)
})

test("the removal observer watches document before the root exists", () => {
  const observers = []
  class RecordingObserver {
    constructor(callback) {
      this.callback = callback
      observers.push(this)
    }
    observe(target) {
      this.target = target
    }
  }
  const document = { documentElement: null }
  const row = {
    nodeType: 1,
    attrs: {},
    children: [],
    closest(selector) {
      return selector.includes("workspace-content") ? row : null
    },
    setAttribute(name, value) {
      this.attrs[name] = value
    },
    getAttribute(name) {
      return this.attrs[name] || ""
    },
  }
  const context = createContext({
    document,
    window: {},
    requestAnimationFrame() {},
    MutationObserver: RecordingObserver,
  })
  new Script(pageScript()).runInContext(context)
  assert.equal(observers.length, 1)
  assert.equal(observers[0].target, document)
  context.window.__shiftWatch.region = ".workspace-content"
  observers[0].callback([
    {
      target: {
        closest() {
          return null
        },
      },
      removedNodes: [row],
    },
  ])
  assert.equal(row.attrs["data-shift-was-in-region"], ".workspace-content")
})

test("a move at the limit is kept after the diagnostic log is full", () => {
  assert.equal(keepSampledMove(399, 1, 2, 8), true)
  assert.equal(keepSampledMove(400, 1, 2, 8), false)
  assert.equal(keepSampledMove(400, 0, 38, 8), true)
  assert.equal(cannotMeasure("webkit", true, ""), true)
  assert.equal(cannotMeasure("chromium", true, ""), false)
  assert.equal(cannotMeasure("chromium", false, "closed"), true)
})

test("the sampler still records a large move after 400 small ones", () => {
  let frame = () => {}
  const button = {
    tagName: "BUTTON",
    id: "",
    classList: [],
    dataset: {},
    parentElement: null,
    offsetLeft: 0,
    offsetTop: 0,
    offsetParent: null,
    offsetWidth: 20,
    offsetHeight: 20,
    closest(selector) {
      return String(selector).includes("data-shift-outline") ? null : button
    },
    getAttribute() {
      return ""
    },
  }
  const context = createContext({
    document: {
      documentElement: {},
      querySelectorAll() {
        return [button]
      },
    },
    window: {},
    performance: { now: () => button.offsetTop },
    requestAnimationFrame(callback) {
      frame = callback
    },
    MutationObserver: class {
      observe() {}
    },
  })
  new Script(pageScript(8)).runInContext(context)
  frame()
  for (let step = 0; step < 500 && !context.window.__boxesTruncated; step += 1) {
    button.offsetTop += 1
    frame()
  }
  assert.equal(context.window.__boxesTruncated, true)
  const kept = context.window.__boxes.length
  button.offsetTop += 38
  frame()
  assert.equal(context.window.__boxes.length, kept + 1)
  const move = context.window.__boxes.at(-1).sources[0]
  assert.equal(move.to.y - move.from.y, 38)
  assert.equal(move.interactive, true)
})

test("the page script parses with the helpers it calls", () => {
  new Script(pageScript())
})
