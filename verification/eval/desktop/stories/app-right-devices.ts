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
      assert.equal(await refusal(none.calls.machines.getOverview()), "forbidden")
      const hostname = (who: PersonClient) =>
        waitFor(
          async () => (await who.calls.machines.getOverview()).hub?.hostname,
          (name) => name !== undefined,
          abort,
          "the gateway to read its own computer",
        )
      assert.equal(await hostname(reader), await hostname(owner))
      assert.deepEqual(
        await reader.calls.machines.listRemoteGateways(),
        await owner.calls.machines.listRemoteGateways(),
      )
      assert.equal((await reader.calls.connection.getGatewayReach()).tunnel, null)
      const activity = await reader.calls.connection.getGatewayActivity()
      assert.equal(activity.busy, false)

      assert.equal(
        await refusal(reader.calls.machines.removeRemoteGateway({ id: computer })),
        "forbidden",
      )
      assert.equal(
        await refusal(reader.calls.machines.deleteBox({ boxId: computer })),
        "forbidden",
      )
      assert.equal(
        await refusal(changer.calls.machines.removeRemoteGateway({ id: computer })),
        "remote_not_found",
        "a plugin that may change computers is answered about the computer",
      )
      assert.equal(
        await refusal(
          changer.calls.machines
            .getRemoteGatewayCredential({ id: computer })
            .then(({ credential }) => credential),
        ),
        "forbidden",
      )
    } finally {
      none.close()
      reader.close()
      changer.close()
    }
  },
)
