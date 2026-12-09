import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  echo,
  firstClose,
  lastMessage,
  lease,
  leader,
  roleOf,
  standingBy,
} from "../pair-leader.ts"

const DRAINING = 4010

export default story(
  {
    rule: "LEAD-003",
    scenario: "standby-relays-and-drain-says-so",
    needs: ["world.pair", "fault.kill", "records.read"],
    world: { gateway: gateway.pair(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const first = await leader(world, abort)
    const standby = first.slot === "a" ? "b" : "a"
    await standingBy(world, abort, standby)
    const viaStandby = await people.owner.client({ replica: standby })
    const before = await echo(viaStandby, abort, "through the standby")
    assert.deepEqual(
      await lease(world),
      { epoch: first.epoch, slot: first.slot, held: true },
      "the turn was served while the leader kept the lease, so the standby relayed it",
    )
    assert.equal(await roleOf(world, standby), "standby")
    const viaLeader = await people.owner.client({ replica: first.slot })
    assert.deepEqual(
      await lastMessage(viaLeader, before),
      await lastMessage(viaStandby, before),
      "the leader's own records hold the turn the standby relayed",
    )

    const died = firstClose(viaStandby, abort)
    await world.faults.kill(first.process, "SIGKILL")
    assert.notEqual(await died, DRAINING, "a leader that died never says it drains")
    const next = await leader(world, abort, first)
    await world.faults.restart(first.process)
    await standingBy(world, abort, first.slot)

    const viaRestarted = await people.owner.client({ replica: first.slot })
    await echo(viaRestarted, abort, "through the restarted standby")
    const old = await lastMessage(viaRestarted, before)
    assert.equal(old?.status, "completed", "the first turn is still there, completed")

    const drained = firstClose(viaRestarted, abort)
    await world.faults.kill(next.process, "SIGTERM")
    assert.equal(await drained, DRAINING, "a leader that hands over says it drains")
    await leader(world, abort, next)
    await world.faults.restart(next.process)
    await standingBy(world, abort, next.slot)
  },
)
