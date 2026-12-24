import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { LAMBDA_KEY as KEY, listenAsLambda, openVault } from "../compute.ts"
import { COMPUTE_AUDIT, auditRecords, type AuditRecord } from "../records/audit.ts"

export default story(
  {
    rule: "COMPUTE-020",
    scenario: "a-group-is-rented-and-given-back",
    needs: ["world.local", "records.read"],
    world: { gateway: gateway.local(), records: [auditRecords] },
  },
  async ({ world, people, abort }) => {
    const lambda = await listenAsLambda()
    try {
      await world.server.restart({
        env: { NESSA_COMPUTE_LAMBDA_API: lambda.url },
      })
      const owner = await people.owner.client()
      await openVault(owner)

      const cloud = "lambda" as const
      const refused = await owner.calls.machines
        .connectComputeAccount({ cloud, key: "wrong" })
        .catch((error: { code?: string }) => error.code)
      assert.equal(refused, "compute_key_refused")
      const connected = await owner.calls.machines.connectComputeAccount({
        cloud,
        key: KEY,
      })
      assert.deepEqual(
        connected.accounts.map((account) => [account.cloud, account.connected]),
        [
          ["boat", false],
          ["modal", false],
          ["lambda", true],
        ],
      )

      await waitFor(
        () => lambda.running(),
        (running) => running === 0,
        abort,
        "a machine whose time was up before to be ended",
      )

      const [offer] = (await owner.calls.machines.listComputeOffers({ cloud })).offers
      assert.equal(offer?.centsPerHour, 75)
      const ask = { cloud, group: "sweep", size: 1, shape: "gpu_1x_a10", seconds: 3600 }
      const started = await owner.calls.machines.startComputeGroup(ask)
      assert.equal(started.machines.length, 1)
      const again = await owner.calls.machines.startComputeGroup(ask)
      assert.deepEqual(again.machines[0]?.id, started.machines[0]?.id)
      assert.equal(lambda.running(), 1)

      assert.equal(
        (await owner.calls.machines.stopComputeGroup({ cloud, group: "sweep" })).stopped,
        1,
      )
      assert.equal(lambda.running(), 0)
      assert.deepEqual(
        (await owner.calls.machines.listComputeGroups({ cloud })).groups,
        [],
      )

      const records = (await world.records.read<AuditRecord>(COMPUTE_AUDIT)).map(
        ({ value }) => value,
      )
      const actions = records.map((record) => record.action)
      for (const action of ["connect_failed", "connected", "start_asked", "stopped"])
        assert.ok(actions.includes(action), `${action} is recorded`)
      assert.ok(
        records.some((record) => record.cause === "time_up" && record.group === "left"),
        "the sweep records what it ended",
      )
      assert.ok(!JSON.stringify(records).includes(KEY), "the key is in no record")
    } finally {
      lambda.close()
    }
  },
)
