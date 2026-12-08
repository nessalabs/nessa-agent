import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { realTimer } from "../../src/time.ts"
import {
  ACCOUNT_PROCESSES,
  agentAccounts,
  type AccountProcess,
} from "../records/agent-accounts.ts"

const LOOKS = 300

const groupRuns = (group: number) => {
  try {
    process.kill(-group, 0)
    return true
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ESRCH") return false
    throw error
  }
}

export default story(
  {
    rule: "AACCT-002",
    scenario: "left-agent-process-ended",
    needs: ["world.local", "records.read", "fault.kill"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [agentAccounts],
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.client()
    const agent = world.agent("codex")
    await agent.queueTurn({
      steps: [
        { do: "run", script: "sleep 600", background: true, outlives: true },
        { do: "end" },
      ],
    })
    const created = await client.conversation.create({ agent: "codex" })
    await client.conversation.submit(
      client.conversation.prepare(created.conversationId, "hold a harness"),
    )
    let status = ""
    for (let look = 0; look < LOOKS && status !== "completed"; look += 1) {
      const view = await client.conversation.read(created.conversationId)
      status = view.messages.at(-1)?.status ?? ""
      if (status !== "completed") await realTimer().sleep(100, abort)
    }
    assert.equal(
      status,
      "completed",
      "the turn that starts the outliving command did not end",
    )
    let held: readonly AccountProcess[] = []
    for (let look = 0; look < LOOKS && held.length === 0; look += 1) {
      held = (await world.records.read<AccountProcess>(ACCOUNT_PROCESSES))
        .map((row) => row.value)
        .filter((record) => record.group !== null && groupRuns(record.group))
      if (held.length === 0) await realTimer().sleep(100, abort)
    }
    assert.ok(held.length > 0, "no running harness has a process record naming its group")
    const killedRun = held[0].run

    await world.faults.kill("gateway", "SIGKILL")
    const outlived = held.filter((record) => groupRuns(record.group as number))
    assert.ok(outlived.length > 0, "no harness outlived the killed gateway")
    await world.faults.restart("gateway")

    let running = outlived
    for (let look = 0; look < LOOKS && running.length > 0; look += 1) {
      await realTimer().sleep(100, abort)
      running = running.filter((record) => groupRuns(record.group as number))
    }
    assert.deepEqual(
      running.map((record) => record.group),
      [],
      "a harness the killed gateway left still runs after the start",
    )
    const records = (await world.records.read<AccountProcess>(ACCOUNT_PROCESSES)).map(
      (row) => row.value,
    )
    assert.ok(
      !records.some((record) => record.run === killedRun),
      "a process record from the killed gateway run is still there",
    )
  },
)
