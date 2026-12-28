import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, installedApp, journaled } from "../apps.ts"
import { refusal } from "../conversations.ts"
import { newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "APPCRED-003",
    scenario: "outside-capabilities-forbidden",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app, principal } = await installedApp(world, owner, "bounded")
    try {
      const own = randomUUID()
      await newChat(app, { sessionId: own, agent: AGENT })
      const attempts: [string, () => Promise<unknown>][] = [
        ["plugins.list", () => app.plugins.list().then(({ items: apps }) => apps)],
        [
          "sessions.rename",
          () => app.sessions.rename({ sessionId: own, title: "renamed" }),
        ],
        ["sessions.delete", () => app.sessions.delete({ sessionId: own })],
      ]
      for (const [method, attempt] of attempts)
        assert.equal(
          await refusal(attempt()),
          "not_allowed",
          `the app's ${method} is forbidden`,
        )
      await waitFor(
        async () =>
          new Set(
            (await journaled(world, principal, "denied")).map((record) => record.method),
          ),
        (methods) => attempts.every(([method]) => methods.has(method)),
        abort,
        "the session journal to record each refused call as denied",
      )
    } finally {
      app.close()
    }
  },
)
