import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  echo,
  firstClose,
  lastMessage,
  leader,
  processOf,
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
    assert.equal(
      await roleOf(world, standby),
      "standby",
      "the standby relayed the turn instead of serving it itself",
    )

    const died = firstClose(viaStandby)
    await world.faults.kill(processOf(first), "SIGKILL")
    assert.notEqual(await died, DRAINING, "a leader that died never says it drains")
    const next = await leader(world, abort, first)
    await world.faults.restart(processOf(first))
    await standingBy(world, abort, first.slot)

    const viaRestarted = await people.owner.client({ replica: first.slot })
    await echo(viaRestarted, abort, "through the restarted standby")
    const old = await lastMessage(viaRestarted, before)
    assert.equal(old?.status, "completed", "the first turn is still there, completed")

    const drained = firstClose(viaRestarted)
    await world.faults.kill(processOf(next), "SIGTERM")
    assert.equal(await drained, DRAINING, "a leader that hands over says it drains")
    await waitFor(
      () => roleOf(world, first.slot),
      (role) => role === "leader",
      abort,
      "the restarted replica to take the lead from the draining one",
    )
    await world.faults.restart(processOf(next))
    await standingBy(world, abort, next.slot)
  },
)
