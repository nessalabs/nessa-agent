import assert from "node:assert/strict"
import test from "node:test"
import { estimateSandboxCost, quantile } from "./sandbox-cost-model.ts"

test("quantile returns 0 for empty input and exact ordered percentiles", () => {
  assert.equal(quantile([], 0.5), 0)
  assert.equal(quantile([10, 2, 8, 4, 6], 0.5), 6)
  assert.equal(quantile([10, 2, 8, 4, 6], 0.99), 10)
  assert.equal(quantile([10, 2, 8, 4, 6], 0.01), 2)
})

test("estimateSandboxCost sums compute and snapshot storage monotonically", () => {
  const idle = estimateSandboxCost({ awakeSeconds: 0, snapshotBytes: 0, wakes: 0 })
  assert.equal(idle.totalUsd, 0)

  const small = estimateSandboxCost({
    awakeSeconds: 60,
    snapshotBytes: 10_000_000,
    wakes: 1,
  })
  const large = estimateSandboxCost({
    awakeSeconds: 600,
    snapshotBytes: 500_000_000,
    wakes: 2,
  })
  assert.ok(small.computeUsd > 0)
  assert.ok(small.storageUsd > 0)
  assert.equal(small.totalUsd, small.computeUsd + small.storageUsd)
  assert.ok(large.totalUsd > small.totalUsd)
})
