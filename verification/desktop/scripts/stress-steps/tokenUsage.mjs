import { DatabaseSync } from "node:sqlite"
import { existsSync } from "node:fs"
import { join } from "node:path"
import { STRESS, TOKENS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { INSTANCE, prompt, send, settled } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "tokenUsages",
  default: 1,
  what: "turns whose prompt result reports token counts: a typed one and one submitted twice, each one row in the owner's token-usage ledger with the counts the agent reported",
  after: 310,
}

/**
 * tokenUsage: a typed turn whose agent reports token counts in its prompt
 * result is one row in the token-usage ledger, owned by the person, with
 * exactly those counts. Then the same submission is sent twice, as a client
 * retries a send whose answer it lost: the second finds the turn settled and
 * records it again, and the ledger still holds one row for it
 * (docs/state/services/gateway/token-usage-ledger.md).
 */
export default async function tokenUsageStep(run, step, failures) {
  const typed = prompt(run, STRESS.tokens, step, " typed")
  const seen = await send(run, run.main.id, typed, failures)
  const { turn } = await settled(run, run.main.id, seen, typed, "completed", failures)
  if (!turn) return
  await expectOneRow(run, run.main.id, turn.executionId, failures)

  const retried = prompt(run, STRESS.tokens, step, " retried")
  const prepared = run.client.conversation.prepare(run.main.id, retried)
  const first = await run.client.conversation.submit(prepared)
  const { turn: settledTurn } = await settled(
    run,
    run.main.id,
    new Set([...seen, turn.executionId]),
    retried,
    "completed",
    failures,
  )
  if (!settledTurn) return
  const again = await run.client.conversation.submit(prepared)
  if (again.executionId !== first.executionId)
    failures.push(
      `the retried submission became turn ${again.executionId}, not ${first.executionId}`,
    )
  await expectOneRow(run, run.main.id, first.executionId, failures)
}

/** Waits for turn `executionId`'s row and checks it is the only one, with {@link TOKENS}. */
async function expectOneRow(run, conversationId, executionId, failures) {
  const rows = await waitFor(() => {
    const found = ledgerRows(run, conversationId, executionId)
    return found.length > 0 ? found : undefined
  }, 20_000)
  if (!rows) {
    failures.push(`turn ${executionId} has no token-usage row`)
    return
  }
  const expected = {
    owner_kind: "person",
    input: TOKENS.inputTokens,
    output: TOKENS.outputTokens,
    reasoning: TOKENS.thoughtTokens,
    cache_read: TOKENS.cachedReadTokens,
  }
  const row = rows[0]
  if (
    rows.length !== 1 ||
    Object.entries(expected).some(([key, value]) => row[key] !== value) ||
    !row.owner_id ||
    !(row.at_ms > 0)
  )
    failures.push(`turn ${executionId}'s token-usage rows are ${JSON.stringify(rows)}`)
}

function ledgerRows(run, conversationId, executionId) {
  const path = join(
    run.stack.gateway.directory,
    "ci",
    "instances",
    INSTANCE,
    "conversations",
    "metadata.sqlite3",
  )
  if (!existsSync(path)) return []
  const database = new DatabaseSync(path, { readOnly: true, timeout: 5_000 })
  try {
    return database
      .prepare(
        `SELECT owner_kind, owner_id, input, output, reasoning, cache_read, at_ms
         FROM token_usage WHERE conversation_id = ? AND execution_id = ?`,
      )
      .all(conversationId, executionId)
      .map((row) => ({ ...row }))
  } finally {
    database.close()
  }
}
