import assert from "node:assert/strict"
import type { AgentHandle, PersonClient } from "../src/api.ts"
import { preparedMessage } from "../src/client-steps.ts"
import { waitFor } from "../src/index.ts"
import { waitForTurn } from "./turns.ts"

let asked = 0

type Step = Readonly<Record<string, unknown>>

type Files = Readonly<Record<string, string>>

export function edits(files: Files): readonly Step[] {
  return Object.entries(files).map(([path, newText]) => ({ do: "edit", path, newText }))
}

export function writesUnreported(files: Files): readonly Step[] {
  return Object.entries(files).map(([path, text]) => ({ do: "write", path, text }))
}

export async function startTurn(
  client: PersonClient,
  claude: AgentHandle,
  sessionId: string,
  steps: readonly Step[],
  text = `change it ${++asked}`,
): Promise<string> {
  await claude.queueTurn({ steps })
  await client.chat.send(await preparedMessage(sessionId, text))
  return text
}

export async function endedTurn(
  client: PersonClient,
  sessionId: string,
  text: string,
  abort: AbortSignal,
) {
  const what = `"${text}" to end`
  return (await waitForTurn(client, sessionId, new Set(), text, abort, what)).turn
}

export async function turnWith(
  client: PersonClient,
  claude: AgentHandle,
  sessionId: string,
  steps: readonly Step[],
  abort: AbortSignal,
  asks?: string,
): Promise<string> {
  const ends = [...steps, { do: "text", chunks: ["Done."] }, { do: "end" }]
  const text = await startTurn(client, claude, sessionId, ends, asks)
  const turn = await endedTurn(client, sessionId, text, abort)
  assert.equal(turn.status, "completed")
  return turn.turnId
}

export function turnThatWrites(
  client: PersonClient,
  claude: AgentHandle,
  sessionId: string,
  files: Files,
  abort: AbortSignal,
  asks?: string,
): Promise<string> {
  return turnWith(client, claude, sessionId, edits(files), abort, asks)
}

export async function keptTurns(
  client: PersonClient,
  sessionId: string,
  abort: AbortSignal,
) {
  const told = await waitFor(
    () => client.sessions.listChangeTurns({ sessionId }),
    (turns) => !turns.keeping,
    abort,
    "the turns to be kept",
  )
  return told.items
}

export async function filesOf(client: PersonClient, sessionId: string, turnId: string) {
  const change = await client.sessions.listChanges({ sessionId, turnId })
  assert.equal(change.state, "ready")
  return change
}
