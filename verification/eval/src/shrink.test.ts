import assert from "node:assert/strict"
import { describe, test } from "node:test"
import { shrink, type Rerun } from "./shrink.ts"

const steps = ["a", "b", "c", "d", "e", "f", "g", "h"]

function failsWith(needed: readonly string[], misses = 0) {
  const seen: (readonly string[])[] = []
  let missesLeft = misses
  const rerun: Rerun<string> = async (candidate) => {
    seen.push(candidate)
    if (!needed.every((step) => candidate.includes(step))) return "missed"
    if (missesLeft > 0) {
      missesLeft -= 1
      return "missed"
    }
    return "reproduced"
  }
  return { rerun, seen }
}

describe("shrinking a failing trace", () => {
  test("keeps only the steps the failure needs, in their order, and says it settled", async () => {
    const { rerun } = failsWith(["c", "f"])
    const shrunk = await shrink(steps, rerun, { reruns: 200, tries: 3 })
    assert.deepEqual(shrunk.steps, ["c", "f"])
    assert.equal(shrunk.settled, true)
  })

  test("a candidate is kept only when a rerun reproduces the failure", async () => {
    const { rerun, seen } = failsWith(["b", "g"])
    const shrunk = await shrink(steps, rerun, { reruns: 200, tries: 3 })
    for (const step of ["b", "g"]) assert.ok(shrunk.steps.includes(step))
    assert.ok(seen.every((candidate) => candidate.length < steps.length))
  })

  test("a candidate that misses is tried every time before it is dropped", async () => {
    const { rerun } = failsWith(["a"], 2)
    const shrunk = await shrink(["a", "b"], rerun, { reruns: 200, tries: 3 })
    assert.deepEqual(shrunk.steps, ["a"])
    const once = failsWith(["a"], 1)
    const dropped = await shrink(["a", "b"], once.rerun, { reruns: 200, tries: 1 })
    assert.deepEqual(dropped.steps, ["a", "b"])
  })

  test("reruns stop at the budget, keeping the smallest trace reproduced so far, unsettled", async () => {
    const { rerun, seen } = failsWith(["h"])
    const shrunk = await shrink(steps, rerun, { reruns: 2, tries: 3 })
    assert.equal(seen.length, 2)
    assert.equal(shrunk.reruns, 2)
    assert.equal(shrunk.settled, false)
    assert.ok(shrunk.steps.includes("h"))
  })

  test("an abort, or a rerun the abort stopped, ends the shrink without counting as a miss", async () => {
    const abort = new AbortController()
    let calls = 0
    const shrunk = await shrink(
      steps,
      async () => {
        calls += 1
        abort.abort()
        return "stopped"
      },
      { reruns: 200, tries: 3, abort: abort.signal },
    )
    assert.equal(calls, 1)
    assert.deepEqual(shrunk.steps, steps)
    assert.equal(shrunk.settled, false)
  })
})
