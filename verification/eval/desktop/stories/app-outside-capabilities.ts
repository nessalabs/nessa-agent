import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { AGENT, appWorld, installedApp, journaled } from "../apps.ts"
import { refusal, until } from "../conversations.ts"

export default story(
  {
    rule: "APPCRED-003",
    scenario: "outside-capabilities-forbidden",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app, principal } = await installedApp(world, owner, "bounded")
    try {
      const own = randomUUID()
      await app.conversation.create({ conversationId: own, agent: AGENT })
      const attempts: [string, () => Promise<unknown>][] = [
        ["apps.installed", () => app.apps.installed()],
        ["conversation.rename", () => app.conversation.rename(own, "renamed")],
        ["conversation.delete", () => app.conversation.delete(own)],
      ]
      for (const [method, attempt] of attempts)
        assert.equal(
          await refusal(attempt()),
          "forbidden",
          `the app's ${method} is forbidden`,
        )
      const denied = await until(
        async () =>
          new Set(journaled(world, principal, "denied").map((record) => record.method)),
        (methods) => attempts.every(([method]) => methods.has(method)),
        abort,
      )
      for (const [method] of attempts)
        assert.ok(
          denied.has(method),
          `the session journal records the app's ${method} as denied`,
        )
    } finally {
      app.close()
    }
  },
)
