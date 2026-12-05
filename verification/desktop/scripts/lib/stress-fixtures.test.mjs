import { strict as assert } from "node:assert"
import { test } from "node:test"

import { fixtures, neededBy, order, startFixtures } from "./stress-fixtures.mjs"

const NAMES = ["a", "b", "c", "d"]

function pairs(names) {
  return names.flatMap((from, i) => names.slice(i + 1).map((to) => [from, to]))
}

function graphs(names, edges) {
  const out = []
  for (let mask = 0; mask < 1 << edges.length; mask += 1) {
    const needs = Object.fromEntries(names.map((name) => [name, []]))
    edges.forEach(([from, to], at) => {
      if (mask & (1 << at)) needs[from].push(to)
    })
    out.push(needs)
  }
  return out
}

function acyclic(needs) {
  const names = Object.keys(needs)
  const reach = (from, seen = new Set()) => {
    for (const next of needs[from]) {
      if (seen.has(next)) continue
      seen.add(next)
      reach(next, seen)
    }
    return seen
  }
  return names.every((name) => !reach(name).has(name))
}

function registry(needs, { failStart, setsSame, failClose } = {}, events = []) {
  return Object.fromEntries(
    Object.entries(needs).map(([name, list]) => [
      name,
      {
        name,
        needs: list,
        async start(context) {
          for (const need of list)
            assert.ok(context.fixtures[need], `${name} started before ${need}`)
          events.push(["start", name])
          if (name === failStart) throw new Error(`start ${name}`)
          return {
            environment:
              setsSame && (name === setsSame || name === "a")
                ? { SHARED: name }
                : { [`ENV_${name}`]: name },
            async close() {
              events.push(["close", name])
              if (name === failClose) throw new Error(`close ${name}`)
            },
          }
        },
      },
    ]),
  )
}

test("order throws exactly when the needs graph has a cycle, over every graph on three fixtures", () => {
  const names = ["a", "b", "c"]
  const edges = names.flatMap((from) =>
    names.filter((to) => to !== from).map((to) => [from, to]),
  )
  let cycles = 0
  for (const needs of graphs(names, edges)) {
    const registered = registry(needs)
    if (acyclic(needs)) {
      const sorted = order(names, registered)
      assert.deepEqual([...sorted].sort(), names)
      for (const name of names)
        for (const need of needs[name])
          assert.ok(sorted.indexOf(need) < sorted.indexOf(name))
    } else {
      cycles += 1
      assert.throws(() => order(names, registered), /cycle/)
    }
  }
  assert.ok(cycles > 0)
})

test("an unknown fixture throws, named or needed", () => {
  assert.throws(() => order(["nope"], registry({ a: [] })), /unknown stress fixture nope/)
  assert.throws(
    () => order(["a"], registry({ a: ["ghost"] })),
    /unknown stress fixture ghost \(needed by a\)/,
  )
  assert.throws(
    () => neededBy([{ plan: { needs: ["ghost"] } }], registry({ a: [] })),
    /unknown stress fixture ghost/,
  )
})

test("neededBy closes over needs from plan and pair exports", () => {
  const registered = registry({ a: ["b"], b: [], c: [], d: ["c"] })
  assert.deepEqual(
    neededBy([{ plan: { needs: ["a"] } }, { pair: { needs: ["a"] } }, {}], registered),
    ["b", "a"],
  )
  assert.deepEqual(neededBy([{ pair: { needs: ["d"] } }], registered), ["c", "d"])
  assert.deepEqual(neededBy([], registered), [])
})

test("every lifecycle over every acyclic graph on four fixtures holds the invariants", async () => {
  const dags = graphs(
    NAMES,
    pairs(NAMES).map(([low, high]) => [high, low]),
  )
  let runs = 0
  for (const needs of dags) {
    const faults = [
      {},
      ...NAMES.map((name) => ({ failStart: name })),
      ...NAMES.filter((name) => name !== "a").map((name) => ({ setsSame: name })),
      ...NAMES.map((name) => ({ failClose: name })),
    ]
    for (const fault of faults) {
      const events = []
      const registered = registry(needs, fault, events)
      const sorted = order(NAMES, registered)
      const starts = () =>
        events.filter(([kind]) => kind === "start").map(([, name]) => name)
      const closes = () =>
        events.filter(([kind]) => kind === "close").map(([, name]) => name)
      const failing = fault.failStart ?? fault.setsSame
      if (failing) {
        const position = sorted.indexOf(
          fault.setsSame
            ? sorted.indexOf("a") > sorted.indexOf(failing)
              ? "a"
              : failing
            : failing,
        )
        await assert.rejects(
          startFixtures(NAMES, {}, registered),
          /start|both set SHARED/,
        )
        assert.deepEqual(starts(), sorted.slice(0, position + 1))
        const returned = fault.failStart ? starts().slice(0, -1) : starts()
        assert.deepEqual(closes(), [...returned].reverse())
      } else {
        const started = await startFixtures(NAMES, {}, registered)
        assert.deepEqual(starts(), sorted)
        assert.deepEqual(Object.keys(started.handles).sort(), NAMES)
        assert.deepEqual(
          started.environment,
          Object.fromEntries(NAMES.map((name) => [`ENV_${name}`, name])),
        )
        if (fault.failClose) await assert.rejects(started.close(), /cleanup failed/)
        else await started.close()
        assert.deepEqual(closes(), [...sorted].reverse())
        await started.close()
        assert.deepEqual(closes(), [...sorted].reverse())
      }
      for (const name of NAMES)
        assert.ok(closes().filter((each) => each === name).length <= 1)
      runs += 1
    }
  }
  assert.equal(runs, 64 * 12)
})

test("two fixtures that set the same variable throw and close what started", async () => {
  const events = []
  const registered = registry({ a: [], b: ["a"] }, { setsSame: "b" }, events)
  await assert.rejects(
    startFixtures(["b"], {}, registered),
    /stress fixtures a and b both set SHARED/,
  )
  assert.deepEqual(events, [
    ["start", "a"],
    ["start", "b"],
    ["close", "b"],
    ["close", "a"],
  ])
})

test("a fixture sees the handles and environment of what started before it", async () => {
  const seen = {}
  const registered = {
    a: {
      name: "a",
      needs: [],
      start: async () => ({ environment: { A: "1" }, value: 1 }),
    },
    b: {
      name: "b",
      needs: ["a"],
      start: async (context) => {
        seen.handles = Object.keys(context.fixtures)
        seen.environment = context.environment
        seen.harness = context.harness
        return {}
      },
    },
  }
  const started = await startFixtures(["b"], { harness: "pair" }, registered)
  await started.close()
  assert.deepEqual(seen, { handles: ["a"], environment: { A: "1" }, harness: "pair" })
})

test("the fixture files load, each named by its file, and their needs resolve", () => {
  assert.ok(Object.keys(fixtures).length > 0)
  for (const [name, fixture] of Object.entries(fixtures)) {
    assert.equal(fixture.name, name)
    assert.doesNotThrow(() => order([name]))
  }
})

test("what a fixture defers is closed by the registry, after its handle and newest first, even when its start throws", async () => {
  const events = []
  const registered = {
    a: {
      name: "a",
      needs: [],
      start: async (context) => {
        context.defer(() => events.push("a first"))
        context.defer(() => events.push("a second"))
        return { close: () => events.push("a handle") }
      },
    },
    b: {
      name: "b",
      needs: ["a"],
      start: async (context) => {
        context.defer(() => events.push("b process"))
        throw new Error("b never listened")
      },
    },
  }
  await assert.rejects(startFixtures(["b"], {}, registered), /b never listened/)
  assert.deepEqual(events, ["b process", "a handle", "a second", "a first"])
})
