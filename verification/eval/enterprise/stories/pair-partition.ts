import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"

type Replica = {
  readonly slot: string
  readonly role: string
}

export default story(
  {
    rule: "EVALWORLD-017",
    scenario: "partition-moves-the-lead",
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
    const after = await waitFor(
      () => world.records.read<Replica>("pair.replicas"),
      (read) => {
        const next = read.find((row) => row.value.slot !== leader.value.slot)
        const cut = read.find((row) => row.value.slot === leader.value.slot)
        return next?.value.role === "leader" && cut?.value.role === "stopping"
      },
      abort,
      "the replica that can still see the store to take the lead",
    )
    const next = after.find((row) => row.value.slot !== leader.value.slot)
    assert.equal(next?.value.role, "leader")
  },
)
