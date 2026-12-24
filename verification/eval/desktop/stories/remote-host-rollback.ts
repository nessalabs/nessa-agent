import assert from "node:assert/strict"
import { gateway, story } from "../../src/index.ts"
import { startRemoteLaptop } from "../host-service/remote-laptop.ts"

export default story(
  {
    rule: "HOSTREM-001",
    scenario: "remote-host-broken-update-rolls-back",
    needs: ["world.local"],
    world: { gateway: gateway.local() },
  },
  async ({ world, abort }) => {
    const laptop = await startRemoteLaptop(
      world.id,
      { refusals: { box: null }, configured: ["box"] },
      abort,
    )
    try {
      const added = laptop.host("add", "box", "--bundle", laptop.bundle("0.0.1"))
      assert.equal(added.receipt?.ok, true)
      const gatewayId = added.receipt?.gatewayId as string

      const broken = laptop.host(
        "update",
        "box",
        "--bundle",
        laptop.bundle("0.0.2", { broken: true }),
      )
      assert.equal(broken.receipt?.refusal, "health_failed_rolled_back")
      assert.notEqual(broken.status, 0)
      const afterRollback = laptop.fakes.status("box")
      assert.equal(afterRollback?.serving, true)
      assert.equal(afterRollback?.current, added.receipt?.installed)

      const rows = (laptop.call("remoteGateways.list").items ?? []) as readonly {
        readonly gatewayId: string
      }[]
      assert.equal(rows.length, 1)
      assert.equal(rows[0].gatewayId, gatewayId)
    } finally {
      await laptop.stop()
    }
  },
)
