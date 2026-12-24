import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  ACCOUNT_PROCESSES,
  agentAccounts,
  type AccountProcess,
} from "../records/agent-accounts.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "AACCT-008",
    scenario: "left-agent-process-ended",
    needs: ["world.local", "records.read", "fault.kill"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [agentAccounts],
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    await world.agent("codex").queueTurn({
      steps: [
        { do: "run", script: "sleep 600", background: true, outlives: true },
        { do: "end" },
      ],
    })
    const created = await newChat(client, { agent: "codex" })
    await sendText(client, created.conversationId, "hold a harness")
    await waitFor(
      async () =>
        (
          await client.calls.sessions.get({ conversationId: created.conversationId })
        ).messages.at(-1)?.status,
      (status) => status === "completed",
      abort,
      "the turn that starts the outliving command to end",
    )
    const held = await waitFor(
      async () =>
        (await world.records.read<AccountProcess>(ACCOUNT_PROCESSES))
          .map((row) => row.value)
          .filter((record) => record.group !== null && world.groupRuns(record.group)),
      (running) => running.length > 0,
      abort,
      "a process record naming a running harness group",
    )
    const killedRun = held[0].run

    await world.faults.kill("gateway", "SIGKILL")
    const outlived = held.filter((record) => world.groupRuns(record.group as number))
    assert.ok(outlived.length > 0, "no harness outlived the killed gateway")
    await world.faults.restart("gateway")

    assert.deepEqual(
      outlived
        .filter((record) => world.groupRuns(record.group as number))
        .map((record) => record.group),
      [],
      "a harness the killed gateway left still runs once the gateway serves",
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
