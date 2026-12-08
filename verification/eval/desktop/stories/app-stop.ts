import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import { activity, AGENT, appWorld, installedApp, LONG_TURN } from "../apps.ts"
import { settled, until } from "../conversations.ts"

export default story(
  {
    rule: "APPCRED-004",
    scenario: "stop-ends-runs",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app } = await installedApp(world, owner, "stoppable")
    try {
      const own = randomUUID()
      await app.conversation.create({ conversationId: own, agent: AGENT })
      await world.agent(AGENT).queueTurn(LONG_TURN)
      await app.conversation.submit(app.conversation.prepare(own, "keep working"))
      const running = await until(
        () => activity(owner, "stoppable"),
        (seen) => seen?.running === 1,
        abort,
      )
      assert.equal(running?.running, 1, `the owner sees ${JSON.stringify(running)}`)
      assert.equal(running?.conversations, 1)
      assert.equal(
        await owner.apps.stop("stoppable", randomUUID()),
        1,
        "Stop stops the app's one run",
      )
      assert.equal(await settled(app, own, "keep working", abort), "cancelled")
      const after = await until(
        () => activity(owner, "stoppable"),
        (seen) => seen?.running === 0,
        abort,
      )
      assert.equal(after?.running, 0)
      assert.equal(after?.conversations, 1, "Stop leaves the chat")
    } finally {
      app.close()
    }
  },
)
