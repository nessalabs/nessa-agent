import assert from "node:assert/strict"
import test from "node:test"
import {
  firstShown,
  following,
  lastPlace,
  prompts,
  readTimeline,
  startMarks,
  touches,
} from "./timeline.mjs"

const shown = (at, owner, id, extra = {}) => ({
  at,
  event: "shown",
  owner,
  id,
  x: 0,
  y: 0,
  width: 400,
  height: 200,
  ...extra,
})
const moved = (at, id, x) => ({ at, event: "moved", id, x, y: 0 })

test("a cut last line is left out", () => {
  assert.deepEqual(readTimeline('{"at":1}\n{"at":2}\n{"at":'), [{ at: 1 }, { at: 2 }])
})

test("the first window is the first large one after the start", () => {
  const events = [
    shown(1, "Nessa", 1),
    shown(5, "Nessa", 2, { width: 20 }),
    shown(7, "Nessa", 3),
  ]
  assert.equal(firstShown(events, { owner: "Nessa", from: 2, large: 300 }).id, 3)
  assert.equal(firstShown(events, { owner: "Nessa", from: 8 }), undefined)
})

test("each macOS question counts once, and other windows never", () => {
  const events = [
    shown(1, "SecurityAgent", 1),
    shown(2, "SecurityAgent", 2),
    shown(3, "SecurityAgent", 2),
    shown(4, "Nessa", 3),
    shown(5, "SecurityAgent", 4, { width: 10 }),
    shown(6, "UserNotificationCenter", 5),
  ]
  assert.deepEqual(
    prompts(events, 2).map(({ id }) => id),
    [2, 5],
  )
  assert.deepEqual(
    prompts(events, 2, 5).map(({ id }) => id),
    [2],
  )
})

test("a follower one step behind is measured by its distance from rest", () => {
  const events = [
    shown(0, "System Settings", 1),
    shown(0, "Nessa", 2, { x: 50 }),
    moved(10, 1, 30),
    moved(20, 2, 80),
  ]
  assert.deepEqual(following(events, 1, 2, 5, 100), { typical: 30, worst: 30, end: 0 })
})

test("a follower that was never seen is not a perfect one", () => {
  const events = [shown(0, "System Settings", 1), moved(10, 1, 30)]
  assert.equal(following(events, 1, 2, 5, 100), undefined)
})

test("start marks are read from the log and other lines passed over", () => {
  const log =
    'x mark="window_shown" since_process_start_ms=812\nnoise\ny mark=gateway_ready since_process_start_ms=3300'
  assert.deepEqual(startMarks(log), [
    { mark: "window_shown", ms: 812 },
    { mark: "gateway_ready", ms: 3300 },
  ])
})

test("a window that only changed its name was not moved", () => {
  const events = [
    shown(0, "System Settings", 1),
    shown(0, "Nessa", 2, { x: 50 }),
    moved(10, 1, 0),
  ]
  assert.equal(following(events, 1, 2, 5, 100), undefined)
})

test("a follower that went away is not measured at its last place", () => {
  const events = [
    shown(0, "System Settings", 1),
    shown(0, "Nessa", 2, { x: 50 }),
    moved(10, 1, 30),
    moved(20, 2, 80),
    { at: 30, event: "gone", id: 2 },
    moved(40, 1, 30),
  ]
  assert.equal(following(events, 1, 2, 5, 100), undefined)
  assert.equal(lastPlace(events, 2), undefined)
  assert.equal(lastPlace(events, 1).x, 30)
})

test("windows touch when they overlap or meet, and not across a gap", () => {
  const settings = { x: 100, y: 100, width: 700, height: 600 }
  const card = (x, y) => ({ x, y, width: 372, height: 108 })
  assert.equal(touches(settings, card(300, 600)), true)
  assert.equal(touches(settings, card(300, 700)), true)
  assert.equal(touches(settings, card(900, 900)), false)
})
