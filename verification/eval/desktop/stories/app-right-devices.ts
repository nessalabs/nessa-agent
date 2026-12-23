import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { PersonClient } from "../../src/api.ts"
import { story, waitFor } from "../../src/index.ts"
import { appWorld, installedApp } from "../apps.ts"
import { openVault } from "../compute.ts"
import { refusal } from "../conversations.ts"

export default story(
  {
    rule: "APPRIGHT-015",
    scenario: "devices-read-changes-nothing",
    needs: ["world.local", "agent.mock"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    await openVault(owner)
    const { app: none } = await installedApp(world, owner, "none", ["chats.read"])
    const { app: reader } = await installedApp(world, owner, "reader", [
      "devices.read.everywhere",
    ])
    const { app: changer } = await installedApp(world, owner, "changer", [
      "devices.change.everywhere",
    ])
    const computer = randomUUID()
    try {
      assert.equal(await refusal(none.devices.list()), "forbidden")
      const hostname = (who: PersonClient) =>
        waitFor(
          async () => (await who.devices.list()).hub?.hostname,
          (name) => name !== undefined,
          abort,
          "the gateway to read its own computer",
        )
      assert.equal(await hostname(reader), await hostname(owner))
      assert.deepEqual(await reader.remote.list(), await owner.remote.list())
      assert.equal((await reader.server.reach()).tunnel, null)
      const activity = await reader.server.activity()
      assert.equal(activity.busy, false)

      assert.equal(await refusal(reader.remote.remove(computer)), "forbidden")
      assert.equal(await refusal(reader.cloud.boxes.delete(computer)), "forbidden")
      assert.equal(
        await refusal(changer.remote.remove(computer)),
        "remote_not_found",
        "a plugin that may change computers is answered about the computer",
      )
      assert.equal(await refusal(changer.remote.credential(computer)), "forbidden")
    } finally {
      none.close()
      reader.close()
      changer.close()
    }
  },
)
