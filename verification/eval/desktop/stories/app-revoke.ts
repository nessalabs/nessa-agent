import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import {
  activity,
  AGENT,
  appWorld,
  audited,
  installedApp,
  queueLongTurn,
} from "../apps.ts"
import { refusal } from "../conversations.ts"

export default story(
  {
    rule: "APPCRED-004",
    scenario: "revoke-stops-runs",
    needs: ["world.local", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app } = await installedApp(world, owner, "busy")
    try {
      for (let index = 0; index < 3; index += 1) {
        const id = randomUUID()
        await app.conversation.create({ conversationId: id, agent: AGENT })
        await queueLongTurn(world, abort)
        await app.conversation.submit(
          app.conversation.prepare(id, `keep working ${index}`),
        )
        await waitFor(
          () => activity(owner, "busy"),
          (seen) => (seen?.running ?? 0) > index,
          abort,
          "the app's runs to show as running",
        )
      }
      const running = await activity(owner, "busy")
      assert.equal(
        running?.running,
        3,
        `the app's 3 runs show as ${JSON.stringify(running)}`,
      )
      assert.equal(
        await refusal(app.conversation.list({})),
        "allowed",
        "a call while they run is not held back",
      )
      await owner.apps.revokeCredentials("busy", randomUUID())
      const after = await waitFor(
        () => activity(owner, "busy"),
        (seen) => seen?.running === 0,
        abort,
        "revoking to stop the app's runs",
      )
      assert.equal(after?.running, 0, "revoking stops what the app left running")
      assert.ok(await audited(world, "busy", "app_conversations", "stopped"))
      assert.notEqual(
        await refusal(app.conversation.list({})),
        "allowed",
        "the revoked session is closed",
      )
    } finally {
      app.close()
    }
  },
)
