import assert from "node:assert/strict"
import type { PersonClient, RecordReader } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { NAMED_FILE_NUDGE_AUDIT, type AuditRecord } from "./records/audit.ts"
import { sendText } from "../src/client-steps.ts"

export async function nudgeDecisions(
  records: RecordReader,
  conversationId: string,
): Promise<readonly AuditRecord[]> {
  return (await records.read<AuditRecord>(NAMED_FILE_NUDGE_AUDIT))
    .map((row) => row.value)
    .filter(
      (value) =>
        (value.target as { conversationId?: unknown } | undefined)?.conversationId ===
        conversationId,
    )
}

export async function decisionFor(
  records: RecordReader,
  conversationId: string,
  settled: string,
  abort: AbortSignal,
): Promise<AuditRecord> {
  const found = await waitFor(
    async () =>
      (await nudgeDecisions(records, conversationId)).find(
        (value) =>
          (value.target as { settledExecutionId?: unknown }).settledExecutionId ===
          settled,
      ),
    (value) => value !== undefined,
    abort,
    `the named-file nudge decision for ${settled}`,
  )
  assert.ok(found)
  return found
}

export async function nudgeTurns(client: PersonClient, conversationId: string) {
  return (await client.sessions.get({ sessionId: conversationId })).messages.filter(
    (each) => each.turnId.startsWith("nudge-"),
  )
}

export async function executionOf(
  client: PersonClient,
  conversationId: string,
  text: string,
): Promise<string> {
  const turn = (await client.sessions.get({ sessionId: conversationId })).messages.find(
    (each) => each.userText === text,
  )
  assert.ok(turn, `the turn ${JSON.stringify(text)} is in the chat`)
  return turn.turnId
}

export async function send(
  client: PersonClient,
  conversationId: string,
  text: string,
): Promise<ReadonlySet<string>> {
  const before = await client.sessions.get({ sessionId: conversationId })
  const seen = new Set(before.messages.map((each) => each.turnId))
  await sendText(client, conversationId, text)
  return seen
}

export async function queueNext(
  agent: { queueTurn(turn: unknown): Promise<void> },
  turn: unknown,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    async () => {
      try {
        await agent.queueTurn(turn)
        return true
      } catch (error) {
        if (error instanceof Error && error.message.includes("has not played the turn"))
          return false
        throw error
      }
    },
    (queued) => queued,
    abort,
    "the agent to start the turn queued before",
  )
}

export const roomToQueue = { do: "pause", ms: 1_500 } as const
