import assert from "node:assert/strict"
import { DatabaseSync } from "node:sqlite"
import type { AgentFrame, CheckContext, World } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { sessionRecords } from "../desktop/stores.ts"
import { sendText } from "../src/client-steps.ts"
import { isEnded, seedConversation, type TurnMessage } from "./turns.ts"

const BUSY = 5
const TRIES = 8

export interface Saves {
  killAfter(
    reached: (saved: string) => boolean,
    world: World,
    abort: AbortSignal,
  ): Promise<boolean>
  close(): void
}

export function savesFrom(directory: string): Saves {
  const database = new DatabaseSync(sessionRecords(directory), {
    readOnly: true,
    timeout: 0,
  })
  const newest = Number(
    database.prepare("SELECT max(rowid) AS newest FROM event_records").get()?.newest ?? 0,
  )
  const after = database.prepare(
    "SELECT payload FROM event_records WHERE rowid > ? ORDER BY rowid",
  )
  const text = () =>
    after
      .all(newest)
      .map((row) => Buffer.from(row.payload as Uint8Array).toString("utf8"))
      .join("\n")
  let closed = false
  return {
    async killAfter(reached, world, abort) {
      while (!closed) {
        abort.throwIfAborted()
        try {
          database.exec("BEGIN")
          const saved = text()
          if (reached(saved)) {
            await world.faults.kill("gateway", "SIGKILL")
            return true
          }
          if (ENDING.test(saved)) return false
        } catch (error) {
          if ((error as { errcode?: number }).errcode !== BUSY) throw error
        } finally {
          if (!closed && database.isTransaction) database.exec("COMMIT")
        }
        await new Promise((resolve) => setImmediate(resolve))
      }
      return false
    },
    close() {
      closed = true
      database.close()
    },
  }
}

export const AGENT_FINISHED = '"Finished"'
export const RESULT_SAVED = '"LocalSettlement"'
export const ENDING = /"stage":"(Settled|Cancelled)"/

export function timesAsked(frames: readonly AgentFrame[], prompt: string): number {
  return frames.filter(({ frame }) => {
    const { method, params } = frame as {
      readonly method?: string
      readonly params?: { readonly prompt?: unknown }
    }
    return method === "session/prompt" && JSON.stringify(params?.prompt).includes(prompt)
  }).length
}

export async function sendThenKill(
  { world, people, abort }: CheckContext,
  prompt: string,
  steps: readonly unknown[],
  reached: (saved: string) => boolean,
  underway: (conversationId: string, words: string) => Promise<void> = async () => {},
): Promise<TurnMessage> {
  const directory = world.gateway?.directory
  assert.ok(directory, "the world runs a gateway")
  const codex = world.agent("codex")
  const before = await people.owner.app()
  for (let attempt = 1; attempt <= TRIES; attempt++) {
    const words = `${prompt} Try ${attempt}.`
    const { conversationId } = await seedConversation(
      before,
      (turn) => codex.queueTurn(turn),
      "codex",
      "Seed.",
      abort,
    )
    await codex.queueTurn({ steps })
    const saves = savesFrom(directory)
    let killed: boolean
    try {
      const kill = saves.killAfter(reached, world, abort)
      await sendText(before, conversationId, words).catch(() => undefined)
      await underway(conversationId, words)
      killed = await kill
    } finally {
      saves.close()
    }
    if (killed) await world.faults.restart("gateway")
    const client = await people.owner.app()
    const turn = await waitFor(
      async () => {
        const view = await client.sessions
          .get({ sessionId: conversationId })
          .catch(() => undefined)
        return view?.messages.filter(({ userText }) => userText === words).at(-1)
      },
      (last) => isEnded(last?.status) && last?.retryOwed !== true,
      abort,
      "the turn to end",
    )
    assert.ok(turn)
    if (killed) return turn
  }
  throw new Error(`in ${TRIES} tries the turn always ended before the kill`)
}
