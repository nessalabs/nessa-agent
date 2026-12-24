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
    const { app: none } = await installedApp(world, owner, "none", ["sessions.read"])
    const { app: reader } = await installedApp(world, owner, "reader", [
      "machines.read.everywhere",
    ])
    const { app: changer } = await installedApp(world, owner, "changer", [
      "machines.change.everywhere",
    ])
    const computer = randomUUID()
    try {
      assert.equal(await refusal(none.machines.getOverview()), "not_allowed")
      const hostname = (who: PersonClient) =>
        waitFor(
          async () => (await who.machines.getOverview()).hub?.hostname,
          (name) => name !== undefined,
          abort,
          "the gateway to read its own computer",
        )
      assert.equal(await hostname(reader), await hostname(owner))
      assert.deepEqual(
        await reader.machines.listRemoteGateways(),
        await owner.machines.listRemoteGateways(),
      )
      assert.equal((await reader.connection.getGatewayReach()).tunnel, null)
      const activity = await reader.connection.getGatewayActivity()
      assert.equal(activity.busy, false)

      assert.equal(
        await refusal(reader.machines.removeRemoteGateway({ remoteGatewayId: computer })),
        "not_allowed",
      )
      assert.equal(
        await refusal(reader.machines.deleteBox({ boxId: computer })),
        "not_allowed",
      )
      assert.equal(
        await refusal(
          changer.machines.removeRemoteGateway({ remoteGatewayId: computer }),
        ),
        "remote_not_found",
        "a plugin that may change computers is answered about the computer",
      )
      assert.equal(
        await refusal(
          changer.machines
            .getRemoteGatewayCredential({ remoteGatewayId: computer })
            .then(({ credential }) => credential),
        ),
        "not_allowed",
      )
    } finally {
      none.close()
      reader.close()
      changer.close()
    }
  },
)
