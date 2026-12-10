import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { CANDIDATES, RECORDING, programsFrom } from "./record-mcp-clients.mjs"

const recording = JSON.parse(readFileSync(RECORDING, "utf8"))

test("each recording names what the agent asks and a set of answers it accepts", () => {
  for (const [agent, recorded] of Object.entries(recording.agents)) {
    assert.match(recorded.asks, /^\d{4}-\d{2}-\d{2}$/, agent)
    if (recorded.accepts === "any") continue
    assert.ok(recorded.accepts.includes(recorded.asks), `${agent} accepts what it asks`)
    for (const version of recorded.accepts)
      assert.ok(CANDIDATES.includes(version), `${agent}: ${version}`)
  }
})

test("a recording names the program it runs, never a download", () => {
  assert.throws(() => programsFrom(["opencode"]), /usage/)
  assert.throws(
    () => programsFrom(["nobody", process.execPath, "1.0.0"]),
    /no MCP opener/,
  )
  assert.throws(
    () => programsFrom(["opencode", "/nowhere/opencode", "1.0.0"]),
    /does not exist/,
  )
  assert.deepEqual(programsFrom(["opencode", process.execPath, "1.18.31"]), [
    { agent: "opencode", binary: process.execPath, version: "1.18.31" },
  ])
})
