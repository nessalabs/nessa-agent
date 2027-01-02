import assert from "node:assert/strict"
import test from "node:test"
import { CHECKS, judge } from "./judge.mjs"

const good = {
  vaultKey: true,
  first: { windowMs: 2900, readyMs: 4700, prompts: 0 },
  second: { panelInFront: false },
  again: { windowMs: 500, readyMs: 1900, prompts: 0 },
  next: { windowMs: 500, readyMs: 4300, prompts: 1, panelInFront: false },
  reconnect: { ended: true, server: 900, lost: 200, back: 2100 },
  running: { windows: 1, panels: 1, gateways: 1 },
  dock: ["Nessa"],
  panelCrash: {
    back: 1900,
    said: ["Nessa Panel crashed: signal 6. Starting it again in 1 s"],
    stayedAway: true,
  },
  quit: { ms: 900, left: ["1 panel", "1 server"] },
  card: {
    pressed: 1,
    afterSettingsMs: 150,
    beside: true,
    words: ["Drag Nessa into the list above"],
    follows: { typical: 2, worst: 9, end: 0 },
  },
}
const result = (check, change) => judge({ ...good, ...change })[check].result

test("a good walk works everywhere", () => {
  for (const check of Object.keys(CHECKS)) assert.equal(result(check, {}), "works", check)
})

test("a walk that saw nothing never counts as working", () => {
  for (const [check, { result: said }] of Object.entries(judge({})))
    assert.equal(said, "unknown", check)
})

test("three questions after an update are broken, and so is one at any other start", () => {
  assert.equal(result("prompts-update", { next: { prompts: 3 } }), "broken")
  assert.equal(result("prompts-update", { again: { prompts: 1 } }), "broken")
  assert.equal(result("prompts-update", { first: undefined }), "unknown")
})

test("an update without a vault key proves nothing about questions", () => {
  assert.equal(result("prompts-update", { vaultKey: false }), "unknown")
})

test("a slow start is broken even when another start was not measured", () => {
  assert.equal(result("startup", { again: { windowMs: 31_000 } }), "broken")
  assert.equal(
    result("startup", { first: undefined, again: { windowMs: 31_000 } }),
    "broken",
  )
  assert.equal(result("startup", { first: undefined }), "unknown")
})

test("a panel that takes the place in front at a start is broken", () => {
  assert.equal(result("startup", { second: { panelInFront: true } }), "broken")
  assert.equal(result("startup", { second: {} }), "unknown")
})

test("a connection that stays away or comes back late is broken", () => {
  assert.equal(
    result("reconnect", { reconnect: { ended: true, server: 900, lost: 100 } }),
    "broken",
  )
  assert.equal(
    result("reconnect", {
      reconnect: { ended: true, server: 900, lost: 100, back: 12_000 },
    }),
    "broken",
  )
  assert.equal(result("reconnect", { reconnect: { ended: true, server: 900 } }), "works")
  assert.equal(result("reconnect", { reconnect: { lost: 100, back: 200 } }), "unknown")
  assert.equal(result("reconnect", { reconnect: { lost: 100 } }), "broken")
  assert.equal(result("reconnect", { reconnect: { ended: true } }), "broken")
})

test("a panel that stays gone after a crash, says nothing, or undoes a quit is broken", () => {
  const crash = (change) =>
    result("panel-crash", { panelCrash: { ...good.panelCrash, ...change } })
  assert.equal(crash({}), "works")
  assert.equal(crash({ back: undefined }), "broken")
  assert.equal(crash({ said: [] }), "broken")
  assert.equal(crash({ stayedAway: false }), "broken")
  assert.equal(crash({ stayedAway: undefined }), "unknown")
  assert.equal(result("panel-crash", { panelCrash: undefined }), "unknown")
})

test("a second panel or an old server left behind is broken", () => {
  assert.equal(
    result("one-icon", { running: { windows: 1, panels: 2, gateways: 1 } }),
    "broken",
  )
  assert.equal(
    result("one-icon", { running: { windows: 1, panels: 1, gateways: 2 } }),
    "broken",
  )
})

test("a second Nessa in the Dock is broken", () => {
  assert.equal(result("one-icon", { dock: ["Nessa", "Nessa Panel"] }), "broken")
  assert.equal(result("one-icon", { dock: [] }), "broken")
  assert.equal(result("one-icon", { dock: undefined }), "unknown")
})

test("a card that needs two presses, comes late, trails or lands wrong is broken", () => {
  const card = (change) => result("access-drag", { card: { ...good.card, ...change } })
  assert.equal(card({ pressed: 2 }), "broken")
  assert.equal(card({ afterSettingsMs: 3000 }), "broken")
  assert.equal(card({ follows: { typical: 60, worst: 90, end: 0 } }), "broken")
  assert.equal(card({ follows: { typical: 2, worst: 9, end: 30 } }), "broken")
  assert.equal(card({ follows: undefined }), "unknown")
})

test("a card that comes before System Settings is broken, and so is one that names a helper", () => {
  const card = (change) => ({ card: { ...good.card, ...change } })
  assert.equal(result("access-drag", card({ afterSettingsMs: -3800 })), "broken")
  assert.equal(result("access-drag", card({ afterSettingsMs: undefined })), "unknown")
  const helper = ["Drag Nessa Messages into the list above"]
  assert.equal(result("access-name", card({ words: helper })), "broken")
  assert.equal(result("access-name", card({ words: [] })), "unknown")
})

test("a card away from System Settings is broken, and one whose place was not seen is unknown", () => {
  const card = (beside) => result("access-drag", { card: { ...good.card, beside } })
  assert.equal(card(false), "broken")
  assert.equal(card(undefined), "unknown")
})

test("a Nessa that does not quit is broken", () => {
  assert.equal(result("quits", { quit: { left: ["1 app"] } }), "broken")
})
