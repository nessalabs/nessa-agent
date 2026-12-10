import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { seedConversation, waitForTurn } from "../turns.ts"

type Readiness = { readonly id: string; readonly readiness: string }

export default story(
  {
    rule: "HOSTRT-009",
    scenario: "onboarding-reads-cached-status",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const route = new URL("/onboarding/agents", world.gateway.url).href
    const codexOnRoute = async () => {
      const response = await fetch(route, { headers: { accept: "application/json" } })
      if (response.status !== 200) return undefined
      const body = (await response.json()) as { agents: readonly Readiness[] }
      return body.agents.find((each) => each.id === "codex")?.readiness
    }
    const kept = await waitFor(
      codexOnRoute,
      (readiness) => readiness === "ready",
      abort,
      "the gateway's own first reading to say codex is ready",
    )
    assert.equal(kept, "ready")

    const client = await people.owner.app()
    const codex = world.agent("codex")
    const { conversationId } = await seedConversation(
      client,
      (turn) => codex.queueTurn(turn),
      "codex",
      "seed onboarding cache conversation",
      abort,
    )
    await codex.queueTurn({ steps: [{ do: "sign-in-expired" }] })
    const before = await client.conversation.read(conversationId)
    const seen = new Set(before.messages.map((each) => each.executionId))
    const refused = "turn refused so the machine's answer changes"
    await client.conversation.submit(client.conversation.prepare(conversationId, refused))
    const { turn } = await waitForTurn(
      client,
      conversationId,
      seen,
      refused,
      abort,
      "the sign-in refusal to settle",
    )
    assert.equal(turn.authenticationRequired, true)

    const asked = await Promise.all(Array.from({ length: 8 }, () => codexOnRoute()))
    assert.deepEqual(
      asked,
      Array.from({ length: 8 }, () => "ready"),
      "unauthenticated reads serve the kept answer and never ask the machine again",
    )

    await client.agents.runtimeStatus()
    const refreshed = await waitFor(
      codexOnRoute,
      (readiness) => readiness === "needs-authentication",
      abort,
      "an authenticated read to refresh what the route serves",
    )
    assert.equal(refreshed, "needs-authentication")
  },
)
