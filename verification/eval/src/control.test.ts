import assert from "node:assert/strict"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, test } from "node:test"
import { registry } from "./capabilities.ts"
import { createControl, readAck } from "./control.ts"
import { realTimer } from "./time.ts"

const wire = JSON.parse(
  readFileSync(new URL("./control-wire.json", import.meta.url), "utf8"),
) as {
  readonly clockLines: readonly unknown[]
  readonly faults: Readonly<Record<string, unknown>>
  readonly ack: Readonly<Record<string, unknown>>
}

const scratch = mkdtempSync(join(tmpdir(), "nessa-eval-control-"))
after(() => rmSync(scratch, { recursive: true, force: true }))

test("the world writes the wire table that nessa-eval-control's tests read", () => {
  const control = createControl(join(scratch, "wire"), realTimer())
  control.warp("monotonic", 3_600_000)
  control.warp("wall", 60_000)
  const { seq: _seq, ...change } = wire.faults
  control.faults(() => change)
  const lines = readFileSync(join(control.dir, "clock.jsonl"), "utf8")
    .split("\n")
    .filter((line) => line.length > 0)
    .map((line) => JSON.parse(line) as unknown)
  assert.deepEqual(lines, wire.clockLines)
  assert.deepEqual(
    JSON.parse(readFileSync(join(control.dir, "faults.json"), "utf8")),
    wire.faults,
  )
  writeFileSync(join(control.dir, "seen", "gateway.json"), JSON.stringify(wire.ack))
  assert.deepEqual(readAck(control.dir, "gateway"), wire.ack)
})

test("the features the registry asks of an eval build are the ones it acknowledges", () => {
  const asked = new Set(
    Object.values(registry).flatMap((entry) =>
      entry.evalFeature === undefined ? [] : [entry.evalFeature],
    ),
  )
  assert.deepEqual([...asked].sort(), [...(wire.ack.features as string[])].sort())
})
