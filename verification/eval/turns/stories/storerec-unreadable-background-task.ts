import assert from "node:assert/strict"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { sendText } from "../../src/client-steps.ts"
import { isEnded, seedConversation, waitForTurn } from "../turns.ts"

const ADDED_LATER = "addedByALaterNessa"

function tasksStore(namespace: string): string {
  return join(namespace, "conversations", "background-tasks.sqlite3")
}

function makeUnreadable(namespace: string): void {
  const database = new DatabaseSync(tasksStore(namespace), { timeout: 5_000 })
  try {
    const changed = database
      .prepare(`UPDATE tasks SET record = json_insert(record, '$.${ADDED_LATER}', 1)`)
      .run()
    assert.equal(Number(changed.changes), 1, "the chat should have saved one task")
  } finally {
    database.close()
  }
}

function savedTasks(namespace: string): string[] {
  const database = new DatabaseSync(tasksStore(namespace), {
    readOnly: true,
    timeout: 5_000,
  })
  try {
    return database
      .prepare("SELECT record FROM tasks")
      .all()
      .map((row) => String(row.record))
  } finally {
    database.close()
  }
}

export default story(
  {
    rule: "STOREREC-001",
    scenario: "nessa-starts-beside-an-unreadable-background-task",
    needs: ["world.local", "agent.mock", "agent.mock.kiro", "fault.kill"],
    world: { gateway: gateway.local(), agents: { kiro: mock.kiro() } },
  },
  async ({ world, people, abort }) => {
    const namespace = world.gateway?.namespace
    assert.ok(namespace, "the world has no local gateway")
    const client = await people.owner.app()
    const kiro = world.agent("kiro")
    const { conversationId } = await seedConversation(
      client,
      (turn) => kiro.queueTurn(turn),
      "kiro",
      "seed a chat with a background task",
      abort,
    )
    await kiro.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Start background task",
          call: {
            server: "nessa-background",
            tool: "start",
            arguments: {
              taskId: "${prompt.id}",
              command: "printf background-eval-output",
              timeoutSeconds: 30,
            },
          },
          save: "background",
        },
        { do: "text", chunks: ["Background task started."] },
        { do: "end" },
      ],
    })
    await sendText(client, conversationId, "start a background command")
    await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) =>
        view.messages.some(
          (message) =>
            message.turnId.startsWith("background-") && isEnded(message.status),
        ),
      abort,
      "the background command to end and its result to be delivered",
    )

    await world.faults.kill("gateway", "SIGKILL")
    makeUnreadable(namespace)
    await world.faults.restart("gateway")

    const after = await people.owner.app()
    const view = await after.sessions.get({ sessionId: conversationId })
    const row = (view.tools ?? []).find((tool) => tool.title === "Background task")
    assert.ok(row, "the task's row is gone from the chat")
    assert.equal(row.status, "failed")
    assert.match(row.details ?? "", /can't be read/)

    const prompt = "go on after the restart"
    const seen = new Set(view.messages.map((message) => message.turnId))
    await sendText(after, conversationId, prompt)
    const { turn } = await waitForTurn(
      after,
      conversationId,
      seen,
      prompt,
      abort,
      "the chat to answer after the restart",
    )
    assert.equal(turn.status, "completed")
    const kept = savedTasks(namespace)
    assert.equal(kept.length, 1)
    assert.ok(kept[0]?.includes(ADDED_LATER), "the unreadable task was rewritten")
  },
)
