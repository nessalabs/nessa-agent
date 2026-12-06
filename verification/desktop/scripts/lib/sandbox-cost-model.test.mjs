import assert from "node:assert/strict"
import { test } from "node:test"
import { cost, poissonTrace, quantile, replay, replayAll } from "./sandbox-cost-model.mjs"

test("a lone turn keeps the sandbox up for the turn and the idle budget", () => {
  assert.deepEqual(replay([{ at: 100, seconds: 30 }], { idleAfterSeconds: 60 }), {
    awakeSeconds: 90,
    wakes: 1,
    turns: 1,
    turnsThatWaited: 1,
  })
})

test("a turn inside the idle budget extends one wake, one after it wakes again", () => {
  const turns = [
    { at: 0, seconds: 10 },
    { at: 60, seconds: 10 },
    { at: 200, seconds: 10 },
  ]
  assert.deepEqual(replay(turns, { idleAfterSeconds: 60 }), {
    awakeSeconds: 70 + 60 + 10 + 60,
    wakes: 2,
    turns: 3,
    turnsThatWaited: 2,
  })
  assert.equal(replay(turns, { idleAfterSeconds: 200 }).wakes, 1)
})

test("a turn that arrives while another runs waits for it", () => {
  const turns = [
    { at: 0, seconds: 100 },
    { at: 10, seconds: 100 },
  ]
  assert.equal(replay(turns, { idleAfterSeconds: 0 }).awakeSeconds, 200)
})

test("wake and sleep time are paid once per wake", () => {
  const turns = [
    { at: 0, seconds: 10 },
    { at: 1000, seconds: 10 },
  ]
  const plain = replay(turns, { idleAfterSeconds: 60 })
  const slow = replay(turns, { idleAfterSeconds: 60, wakeSeconds: 5, sleepSeconds: 3 })
  assert.equal(slow.awakeSeconds, plain.awakeSeconds + 2 * 8)
})

test("no turns cost only what sleeps", () => {
  const price = {
    awakePerSecond: 1,
    asleepDiskGb: 10,
    asleepDiskPerGbMonth: 0.1,
    snapshotGb: 2,
    snapshotPerGbMonth: 0.05,
    perWake: 0.5,
    flatPerMonth: 5,
  }
  assert.equal(
    cost({ awakeSeconds: 0, wakes: 0, chats: 3, days: 30 }, price),
    3 + 0.3 + 5,
  )
  assert.equal(
    cost({ awakeSeconds: 100, wakes: 4, chats: 0, days: 30 }, price),
    100 + 2 + 5,
  )
})

test("a longer idle budget never wakes more and never sleeps more", () => {
  const trace = poissonTrace({
    chats: 10,
    days: 5,
    activeHours: 4,
    turnsPerActiveHour: 8,
    turnSeconds: 90,
    seed: 7,
  })
  let last = null
  for (const idleAfterSeconds of [60, 120, 300, 900]) {
    const now = replayAll(trace, { idleAfterSeconds })
    if (last) {
      assert.ok(now.wakes <= last.wakes)
      assert.ok(now.awakeSeconds >= last.awakeSeconds)
    }
    assert.equal(now.turns, trace.flat().length)
    last = now
  }
})

test("a trace is the same for the same seed and keeps to its windows", () => {
  const options = {
    chats: 2,
    days: 2,
    activeHours: 4,
    turnsPerActiveHour: 10,
    turnSeconds: 60,
    seed: 3,
  }
  const trace = poissonTrace(options)
  assert.deepEqual(trace, poissonTrace(options))
  for (const turns of trace)
    for (const turn of turns) {
      const inDay = turn.at % 86_400
      assert.ok(inDay >= 8 * 3600 && inDay <= 16 * 3600)
    }
})

test("quantiles are nearest rank", () => {
  assert.equal(quantile([], 0.5), null)
  assert.equal(quantile([3, 1, 2], 0.5), 2)
  assert.equal(quantile([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 0.95), 10)
  assert.equal(quantile([1, 2, 3, 4], 0), 1)
})
