import assert from "node:assert/strict"
import { existsSync, mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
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
    const served = world.gateway
    assert.ok(served !== undefined, "local gateway must be running")
    const route = new URL("/onboarding/agents", served.url).href
    const codexOnRoute = async () => {
      const response = await fetch(route, { headers: { accept: "application/json" } })
      if (response.status !== 200) return undefined
      const body = (await response.json()) as { agents: readonly Readiness[] }
      return body.agents.find((each) => each.id === "codex")?.readiness
    }
    const home = join(served.directory, "home")
    assert.ok(existsSync(home), `the gateway's home ${home} exists`)
    const signIn = (token: string) => {
      mkdirSync(join(home, ".codex"), { recursive: true })
      writeFileSync(
        join(home, ".codex", "auth.json"),
        JSON.stringify({ tokens: { token } }),
      )
    }

    await waitFor(
      codexOnRoute,
      (readiness) => readiness === "needs-authentication",
      abort,
      "the gateway's own first reading to say codex needs signing in",
    )
    const together = await Promise.all(Array.from({ length: 8 }, () => codexOnRoute()))
    assert.deepEqual(
      together,
      Array.from({ length: 8 }, () => "needs-authentication"),
    )

    signIn("first")
    await waitFor(
      codexOnRoute,
      (readiness) => readiness === "ready",
      abort,
      "the gateway's own recheck to notice a sign-in made outside it",
    )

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
    const refused = "turn refused for an expired sign-in"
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
    await waitFor(
      codexOnRoute,
      (readiness) => readiness === "needs-authentication",
      abort,
      "the kept answer to follow the refusal the gateway kept",
    )

    signIn("second sign-in")
    await waitFor(
      async () => {
        await client.agents.runtimeStatus()
        return codexOnRoute()
      },
      (readiness) => readiness === "ready",
      abort,
      "an authenticated read to refresh the kept answer after signing in again",
    )
  },
)
