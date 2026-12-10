import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"

const BUDGET = 6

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
    const before = await owner.agents.runtimeStatus()
    for (let attempt = 0; attempt < BUDGET; attempt += 1) {
      const answer = await recheck((id) => owner.agents.recheckRuntimes(id))
      assert.ok(
        answer.code === "started" || answer.code === "temporarily_unavailable",
        `Re-check ${attempt + 1} of ${BUDGET} is within the budget: ${answer.code}`,
      )
    }
    const late = await recheck((id) => owner.agents.recheckRuntimes(id, "codex"))
    assert.equal(late.code, "rate_limited", "a seventh Re-check in a minute is refused")
    const wait = (late.details as { retryAfterMs?: unknown } | undefined)?.retryAfterMs
    assert.ok(
      typeof wait === "number" && wait > 0 && wait <= 60_000,
      `the refusal says how long to wait: ${String(wait)}`,
    )
    const after = await owner.agents.runtimeStatus()
    assert.equal(after.gatewayEpoch, before.gatewayEpoch)
  },
)
