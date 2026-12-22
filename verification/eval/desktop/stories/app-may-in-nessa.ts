import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { activity, AGENT, appWorld, connectApp, installedApp } from "../apps.ts"
import { refusal } from "../conversations.ts"
import {
  askSwitch,
  hostWindow,
  openAppPage,
  settledApps,
  switchedOn,
} from "../pages/apps.ts"

const APP = "bounded"

export default story(
  {
    rule: "PLUGIN-020",
    scenario: "settled-by-the-gateway",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const { app: before } = await installedApp(world, owner, APP, ["list", "create"])
    let after: typeof before | undefined
    try {
      assert.equal(await refusal(before.conversation.list({})), "allowed")
      const { window } = await hostWindow(people.owner, abort)
      const page = window.page
      await openAppPage(page, abort, APP)
      const list = askSwitch(page, APP, "list")
      const create = askSwitch(page, APP, "create")
      await list.waitFor()
      assert.deepEqual([await switchedOn(list), await switchedOn(create)], [true, true])

      await list.click()
      await waitFor(
        () => switchedOn(list),
        (on) => !on,
        abort,
        "the switch to show off",
      )
      await settledApps(page, abort, "Turning a permission off")
      assert.equal(await switchedOn(create), true, "the other one stays on")
      assert.deepEqual((await owner.apps.permissions(APP)).turnedOff, ["list"])
      await waitFor(
        () => refusal(before.conversation.list({})),
        (said) => said !== "allowed",
        abort,
        "the credential it held to end",
      )

      const issued = await owner.apps.issueCredential(APP, randomUUID())
      after = await connectApp(world, issued.credential)
      assert.equal(await refusal(after.conversation.list({})), "forbidden")
      assert.equal(
        await refusal(
          after.conversation.create({ conversationId: randomUUID(), agent: AGENT }),
        ),
        "allowed",
      )

      await openAppPage(page, abort, APP)
      assert.equal(await switchedOn(list), false, "it is still off when read again")
      await list.click()
      await waitFor(
        () => switchedOn(list),
        (on) => on,
        abort,
        "the switch to show on",
      )
      assert.deepEqual((await owner.apps.permissions(APP)).turnedOff, [])
      assert.ok(await activity(owner, APP), "the app stays installed")
      assert.deepEqual(window.errors(), [])
    } finally {
      before.close()
      after?.close()
    }
  },
)
