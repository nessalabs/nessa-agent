import assert from "node:assert/strict"
import { describe, test } from "node:test"
import { SHRINK_RERUNS, SHRINK_TRIES } from "./run.ts"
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
    assert.deepEqual(seen[0], steps)
    assert.ok(seen.slice(1).every((candidate) => candidate.length < steps.length))
  })

  test("a trace whose replay never reproduces the failure is not shrunk and says so", async () => {
    const seen: (readonly string[])[] = []
    const shrunk = await shrink(
      steps,
      async (candidate) => {
        seen.push(candidate)
        return "missed"
      },
      { reruns: 200, tries: 3 },
    )
    assert.deepEqual(seen, [steps, steps, steps])
    assert.deepEqual(shrunk, {
      steps,
      reruns: 3,
      settled: false,
      reproduced: false,
      stopped: false,
    })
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

  test("an abort ends the shrink at the next rerun, keeping the best trace so far, unsettled", async () => {
    const abort = new AbortController()
    let calls = 0
    const shrunk = await shrink(
      steps,
      async (candidate) => {
        calls += 1
        if (calls === 2) abort.abort()
        return candidate.includes("h") ? "reproduced" : "missed"
      },
      { reruns: 200, tries: 3, abort: abort.signal },
    )
    assert.equal(calls, 2)
    assert.deepEqual(shrunk.steps, ["e", "f", "g", "h"])
    assert.equal(shrunk.settled, false)
  })

  test("at the runner's limits, a 50-step trace settles on a few needed steps, near or far apart", async () => {
    const trace = Array.from({ length: 50 }, (_, index) => String(index))
    for (const needed of [
      ["5", "30"],
      ["10"],
      ["3", "17", "41"],
      ["0", "49"],
      ["1", "2", "3", "4", "5"],
    ]) {
      const { rerun } = failsWith(needed)
      const shrunk = await shrink(trace, rerun, {
        reruns: SHRINK_RERUNS,
        tries: SHRINK_TRIES,
      })
      assert.deepEqual(shrunk.steps, needed)
      assert.equal(shrunk.settled, true)
    }
  })
  test("a rerun the abort cut short is no evidence: the original is not called unreproduced, and a last candidate does not settle", async () => {
    const cutOriginal = new AbortController()
    const original = await shrink(
      ["a", "b"],
      async () => {
        cutOriginal.abort()
        return "missed"
      },
      { reruns: 200, tries: 1, abort: cutOriginal.signal },
    )
    assert.deepEqual(original, {
      steps: ["a", "b"],
      reruns: 1,
      settled: false,
      reproduced: false,
      stopped: true,
    })
    const cutLast = new AbortController()
    let calls = 0
    const last = await shrink(
      ["a", "b"],
      async (candidate) => {
        calls += 1
        if (candidate.length === 1 && candidate[0] === "b") {
          cutLast.abort()
          return "missed"
        }
        return candidate.includes("a") ? "reproduced" : "missed"
      },
      { reruns: 200, tries: 2, abort: cutLast.signal },
    )
    assert.equal(last.settled, false)
    assert.equal(last.stopped, true)
    assert.deepEqual(last.steps, ["a", "b"])
  })
})
