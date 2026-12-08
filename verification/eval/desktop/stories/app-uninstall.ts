import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story } from "../../src/index.ts"
import {
  activity,
  AGENT,
  appWorld,
  audited,
  connectApp,
  install,
  installedApp,
  journaled,
} from "../apps.ts"
import { refusal, until } from "../conversations.ts"

export default story(
  {
    rule: "APPCRED-004",
    scenario: "uninstall-erases",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app, credential, principal } = await installedApp(world, owner, "leaving")
    try {
      await app.conversation.create({ conversationId: randomUUID(), agent: AGENT })
      assert.equal((await activity(owner, "leaving"))?.conversations, 1)
      await owner.apps.uninstall("leaving", randomUUID())
      assert.notEqual(
        await refusal(app.conversation.list({})),
        "allowed",
        "the open session ends",
      )
      assert.notEqual(
        await refusal(connectApp(world, credential).then((client) => client.close())),
        "allowed",
        "the credential signs in no more",
      )
      assert.ok(audited(world, "leaving", "app_credential", "revoked"))
      assert.ok(audited(world, "leaving", "app_conversations", "erased"))
      assert.ok(
        journaled(world, principal, "entered").length > 0,
        "the journal has the app's session",
      )
      const ended = await until(
        async () => journaled(world, principal, "ended").length,
        (count) => count > 0,
        abort,
      )
      assert.ok(ended > 0, "the journal records the app's closed session")
      await install(owner, "leaving", ["list"])
      assert.equal(
        (await activity(owner, "leaving"))?.conversations,
        0,
        "installed again, it starts with nothing",
      )
    } finally {
      app.close()
    }
  },
)
