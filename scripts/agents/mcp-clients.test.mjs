import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import {
  CANDIDATES,
  RECORDING,
  RELEASES,
  recordedRelease,
} from "./record-mcp-clients.mjs"

const releases = JSON.parse(readFileSync(RELEASES, "utf8"))
const recording = JSON.parse(readFileSync(RECORDING, "utf8"))

test("every pinned agent's MCP handshake is recorded from the pinned version", () => {
  assert.deepEqual(
    Object.keys(recording.agents).sort(),
    Object.keys(releases.agents).sort(),
  )
  for (const [agent, recorded] of Object.entries(recording.agents)) {
    assert.equal(
      recorded.version,
      recordedRelease(releases, agent).version,
      `${agent}'s pin moved; run node scripts/agents/record-mcp-clients.mjs`,
    )
  }
})

test("each recording names what the agent asks and a set of answers it accepts", () => {
  for (const [agent, recorded] of Object.entries(recording.agents)) {
    assert.match(recorded.asks, /^\d{4}-\d{2}-\d{2}$/, agent)
    if (recorded.accepts === "any") continue
    assert.ok(recorded.accepts.includes(recorded.asks), `${agent} accepts what it asks`)
    for (const version of recorded.accepts)
      assert.ok(CANDIDATES.includes(version), `${agent}: ${version}`)
  }
})
