import assert from "node:assert/strict"
import type { AgentHandle, PersonClient } from "../src/api.ts"
import { preparedMessage } from "../src/client-steps.ts"
import { waitForTurn } from "./turns.ts"

let asked = 0

export async function turnThatWrites(
  client: PersonClient,
  claude: AgentHandle,
  sessionId: string,
  files: Readonly<Record<string, string>>,
  abort: AbortSignal,
  text = `change it ${++asked}`,
): Promise<string> {
  await claude.queueTurn({
    steps: [
      ...Object.entries(files).map(([path, written]) => ({
        do: "write" as const,
        path,
        text: written,
      })),
      { do: "text", chunks: ["Done."] },
      { do: "end" },
    ],
  })
  await client.chat.send(await preparedMessage(sessionId, text))
  const { turn } = await waitForTurn(
    client,
    sessionId,
    new Set(),
    text,
    abort,
    "the turn that writes",
  )
  assert.equal(turn.status, "completed")
  return turn.turnId
}
