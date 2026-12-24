import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type {
  AgentRuntimeRateLimitedDetails,
  AgentsRuntimeStatusResult,
} from "@nessa/client/internal"
import { gateway, mock, story } from "../../src/index.ts"

async function recheck(
  recheckRuntimes: (requestId: string) => Promise<unknown>,
): Promise<{ code: string; details?: unknown }> {
  try {
    await recheckRuntimes(randomUUID())
    return { code: "started" }
  } catch (error) {
    const { code, details } = error as { code?: unknown; details?: unknown }
    return { code: typeof code === "string" ? code : String(error), details }
  }
}

export default story(
  {
    rule: "RUNUPD-009",
    scenario: "recheck-rate-limited",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
    const owner = await people.owner.app()
    const before = await owner.calls.agents.listRuntimes()
    let late = await recheck((id) =>
      owner.calls.agents.checkRuntimes({ agent: "codex" }, { requestId: id }),
    )
    for (let attempt = 1; late.code !== "rate_limited"; attempt += 1) {
      assert.ok(
        late.code === "started" || late.code === "temporarily_unavailable",
        `Re-check ${attempt} is within the budget: ${late.code}`,
      )
      assert.ok(attempt <= 16, "a burst of Re-checks is limited")
      late = await recheck((id) =>
        owner.calls.agents.checkRuntimes({ agent: "codex" }, { requestId: id }),
      )
    }
    const wait = (late.details as AgentRuntimeRateLimitedDetails | undefined)
      ?.retryAfterMs
    assert.ok(
      typeof wait === "number" && wait > 0 && wait <= 60_000,
      `the refusal says how long to wait: ${String(wait)}`,
    )
    const codexGeneration = (status: AgentsRuntimeStatusResult) =>
      status.agents.find((each) => each.agent === "codex")?.generation
    const refused = await owner.calls.agents.listRuntimes()
    const again = await recheck((id) =>
      owner.calls.agents.checkRuntimes({ agent: "codex" }, { requestId: id }),
    )
    assert.equal(again.code, "rate_limited")
    const after = await owner.calls.agents.listRuntimes()
    assert.equal(after.gatewayEpoch, before.gatewayEpoch)
    assert.equal(
      codexGeneration(after),
      codexGeneration(refused),
      "a refused Re-check starts no capture",
    )
  },
)
