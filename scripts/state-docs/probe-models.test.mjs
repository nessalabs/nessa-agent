import { test } from "node:test"
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { fileURLToPath } from "node:url"

import {
  defaultConcurrency,
  isTransientTlcFailure,
  parseProbeArgs,
  pickBaselineFailure,
  runBounded,
  runWithTransientRetry,
} from "./probe-models.mjs"

const script = fileURLToPath(new URL("./probe-models.mjs", import.meta.url))
test("probe command fails clearly on bare Node when its renderer is absent", () => {
  for (const [args, error] of [
    [[], "renderer-required"],
    [["--install"], "renderer-required"],
    [["--install", "--page=../fixture"], "invalid-arguments"],
    [["--install", "--registered"], "renderer-required"],
    [["--page=../fixture"], "invalid-arguments"],
    [["--page=one", "--page=one"], "invalid-arguments"],
    [["--page=known-page"], "renderer-required"],
    [["--registered"], "renderer-required"],
    [["--registered", "--page=known-page"], "invalid-arguments"],
    [["--jobs=2"], "renderer-required"],
    [["--jobs", "2"], "renderer-required"],
    [["--jobs=0"], "invalid-arguments"],
    [["--jobs=-1"], "invalid-arguments"],
    [["--jobs=abc"], "invalid-arguments"],
    [["--jobs"], "invalid-arguments"],
    [["--jobs=2", "--jobs=3"], "invalid-arguments"],
  ]) {
    const result = spawnSync(process.execPath, [script, ...args], {
      env: { ...process.env, NESSA_DOCS_ROOT: "" },
      encoding: "utf8",
      timeout: 5000,
    })
    assert.ifError(result.error)
    assert.equal(result.status, 2)
    assert.equal(result.stderr, "")
    assert.equal(JSON.parse(result.stdout).error, error)
  }
})

test("defaultConcurrency caps parallelism at 4 and floors at 1", () => {
  assert.equal(defaultConcurrency(1), 1)
  assert.equal(defaultConcurrency(2), 2)
  assert.equal(defaultConcurrency(4), 4)
  assert.equal(defaultConcurrency(16), 4)
  assert.equal(defaultConcurrency(0), 1)
})

test("isTransientTlcFailure matches only failed runs with TLC exit code 150, abort messages, or NamedInputStream races", () => {
  assert.equal(
    isTransientTlcFailure({
      state: "failed",
      message: "TLC exited with exit code 150: Module-Table lookup failure",
    }),
    true,
  )
  assert.equal(
    isTransientTlcFailure({
      state: "failed",
      message: "***Internal error: Unable to create NamedInputStream in toIStream method",
    }),
    true,
  )
  assert.equal(
    isTransientTlcFailure({
      state: "failed",
      message: "*** Abort messages: 1",
    }),
    true,
  )
  assert.equal(isTransientTlcFailure({ state: "failed", message: "syntax error" }), false)
  assert.equal(isTransientTlcFailure({ state: "broke", message: "exit code 150" }), false)
  assert.equal(isTransientTlcFailure({ state: "passed" }), false)
})

test("runWithTransientRetry retries up to three times on transient TLC failure and stops on abort or fourth failure", async () => {
  let attempts = 0
  const recovered = await runWithTransientRetry(async () => {
    attempts += 1
    return attempts < 4
      ? { state: "failed", message: "exit code 150" }
      : { state: "broke", result: { broke: [{ rule: "R1" }], unchecked: [] } }
  }, new AbortController().signal)
  assert.equal(attempts, 4)
  assert.equal(recovered.state, "broke")

  let capped = 0
  const failedFourTimes = await runWithTransientRetry(async () => {
    capped += 1
    return { state: "failed", message: "*** Abort messages: 1" }
  }, new AbortController().signal)
  assert.equal(capped, 4)
  assert.equal(failedFourTimes.state, "failed")

  let nonTransient = 0
  await runWithTransientRetry(async () => {
    nonTransient += 1
    return { state: "failed", message: "config error" }
  }, new AbortController().signal)
  assert.equal(nonTransient, 1)

  const abort = new AbortController()
  let abortedAttempts = 0
  await runWithTransientRetry(async () => {
    abortedAttempts += 1
    abort.abort()
    return { state: "failed", message: "exit code 150" }
  }, abort.signal)
  assert.equal(abortedAttempts, 1)
})

test("parseProbeArgs accepts --jobs overrides alongside existing flags", () => {
  assert.deepEqual(parseProbeArgs(["--install", "--jobs=3", "--registered"], 4), {
    install: true,
    registered: true,
    jobs: 3,
    requested: new Set(),
  })
  assert.deepEqual(parseProbeArgs(["--jobs", "2", "--page=alpha"], 4), {
    install: false,
    registered: false,
    jobs: 2,
    requested: new Set(["alpha"]),
  })
  assert.equal(parseProbeArgs(["--install", "--install"], 4), null)
})

test("runBounded enforces concurrency limit and preserves deterministic output order", async () => {
  const items = [40, 5, 25, 10, 15, 1]
  let active = 0
  let peak = 0
  const results = await runBounded(
    items,
    2,
    new AbortController().signal,
    async (delay, index) => {
      active += 1
      peak = Math.max(peak, active)
      await new Promise((resolve) => setTimeout(resolve, delay))
      active -= 1
      return `${index}:${delay}`
    },
  )
  assert.equal(peak, 2)
  assert.deepEqual(results, ["0:40", "1:5", "2:25", "3:10", "4:15", "5:1"])
})

test("runBounded stops dispatching remaining work after abort", async () => {
  const abort = new AbortController()
  const started = []
  const results = await runBounded([0, 1, 2, 3, 4], 2, abort.signal, async (item) => {
    started.push(item)
    if (item === 1) abort.abort()
    await new Promise((resolve) => setTimeout(resolve, 10))
    return item
  })
  assert.deepEqual(results, [0, 1])
  assert.deepEqual(started, [0, 1])
})

test("pickBaselineFailure prefers a later broke or failed run over an earlier cancelled run", () => {
  const broke = { document: "second", state: "broke", message: "rule broke" }
  const cancelled = { document: "first", state: "cancelled", message: "cancelled" }
  const failed = { document: "third", state: "failed", message: "tlc crashed" }
  const passed = { document: "zero", state: "passed" }

  assert.equal(pickBaselineFailure([passed, cancelled, broke]), broke)
  assert.equal(pickBaselineFailure([cancelled, failed, broke]), broke)
  assert.equal(pickBaselineFailure([cancelled, failed]), failed)
  assert.equal(pickBaselineFailure([passed, cancelled]), cancelled)
  assert.equal(pickBaselineFailure([passed]), undefined)
})
