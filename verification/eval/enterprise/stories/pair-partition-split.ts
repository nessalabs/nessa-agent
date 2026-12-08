import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import { portRefuses } from "../../src/store-link.ts"

type Replica = {
  readonly slot: string
  readonly role: string
  readonly storePort: number
}

export default story(
  {
    rule: "EVALWORLD-017",
    scenario: "partition-is-a-split",
    needs: ["world.pair", "fault.partition", "records.read"],
    world: { gateway: gateway.pair() },
  },
  async ({ world, abort }) => {
    const before = await waitFor(
      () => world.records.read<Replica>("pair.replicas"),
      (read) => read.filter((row) => row.value.role === "leader").length === 1,
      abort,
      "a leader before the partition",
    )
    const leader = before.find((row) => row.value.role === "leader")
    assert.ok(leader)
    await world.faults.kill(`link-${leader.value.slot}`)
    assert.equal(await portRefuses(leader.value.storePort, abort), true)
    const after = await waitFor(
      () => world.records.read<Replica>("pair.replicas"),
      (read) =>
        read.find((row) => row.value.slot === leader.value.slot)?.value.role !== "leader",
      abort,
      "the cut replica to lose the lead",
    )
    assert.notEqual(
      after.find((row) => row.value.slot === leader.value.slot)?.value.role,
      "leader",
    )
  },
)
