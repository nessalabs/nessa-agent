import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { activity, AGENT, appWorld, installedApp, startLongTurn } from "../apps.ts"
import { settled } from "../conversations.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "APPCRED-004",
    scenario: "stop-ends-runs",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app } = await installedApp(world, owner, "stoppable")
    try {
      const own = randomUUID()
      await newChat(app, { conversationId: own, agent: AGENT })
      await startLongTurn(world, app, own, "keep working", abort)
      const running = await waitFor(
        () => activity(owner, "stoppable"),
        (seen) => seen?.running === 1,
        abort,
        "the app's turn to show as running",
      )
      assert.equal(running?.conversations, 1)
      assert.equal(
        (
          await owner.calls.plugins.stopSessions(
            { appId: "stoppable" },
            { requestId: randomUUID() },
          )
        ).stopped,
        1,
        "Stop stops the app's one run",
      )
      assert.equal(await settled(app, own, "keep working", abort), "cancelled")
      const after = await waitFor(
        () => activity(owner, "stoppable"),
        (seen) => seen?.running === 0,
        abort,
        "the stopped run to leave the count",
      )
      assert.equal(after?.conversations, 1, "Stop leaves the chat")
      await sendText(app, own, "after the stop")
      assert.equal(
        await settled(app, own, "after the stop", abort),
        "completed",
        "the app keeps its credential after Stop and works again",
      )
    } finally {
      app.close()
    }
  },
)
