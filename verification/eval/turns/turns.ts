import type { ConversationView } from "@nessa/client"
import type { Locator } from "playwright"
import { waitFor, type PersonClient } from "../src/index.ts"

export const STEP_MS = 30_000

const ENDED = new Set(["completed", "failed", "cancelled"])

export type TurnMessage = ConversationView["messages"][number]

export function isEnded(status: string | undefined): boolean {
  return status !== undefined && ENDED.has(status)
}

export function replyText(turn: TurnMessage): string {
  return (turn.parts ?? [])
    .map((part) => ("text" in part && typeof part.text === "string" ? part.text : ""))
    .join("")
}

export async function waitForTurn(
  client: PersonClient,
  conversationId: string,
  seenIds: ReadonlySet<string>,
  userText: string,
  abort: AbortSignal,
  what: string,
): Promise<{ readonly view: ConversationView; readonly turn: TurnMessage }> {
  const result = await waitFor(
    async () => {
      const view = await client.conversation.read(conversationId)
      const turn = view.messages.find(
        (each) =>
          !seenIds.has(each.executionId) &&
          each.userText === userText &&
          isEnded(each.status),
      )
      return turn === undefined ? undefined : { view, turn }
    },
    (found) => found !== undefined,
    abort,
    what,
  )
  if (result === undefined) throw new Error(`missing turn: ${what}`)
  return result
}

export async function sendFromDock(
  client: PersonClient,
  conversationId: string,
  dock: Locator,
  text: string,
): Promise<ReadonlySet<string>> {
  const before = await client.conversation.read(conversationId)
  const seen = new Set(before.messages.map((each) => each.executionId))
  const field = dock.getByRole("textbox", { name: "Message" })
  await field.waitFor({ state: "visible", timeout: STEP_MS })
  await field.fill(text)
  await dock.getByRole("button", { name: "Send" }).click({ timeout: STEP_MS })
  return seen
}

export async function seedConversation(
  client: PersonClient,
  queue: (turn: unknown) => Promise<void>,
  agent: string,
  firstText: string,
  abort: AbortSignal,
  approvalMode?: "ask" | "auto" | "full",
): Promise<{ readonly conversationId: string; readonly firstTurn: TurnMessage }> {
  const created = await client.conversation.create({
    agent,
    ...(approvalMode === undefined ? {} : { approvalMode }),
  })
  const conversationId = created.conversationId
  await queue({ steps: [{ do: "text", chunks: ["Seed reply."] }, { do: "end" }] })
  await client.conversation.submit(client.conversation.prepare(conversationId, firstText))
  const settled = await waitForTurn(
    client,
    conversationId,
    new Set(),
    firstText,
    abort,
    `seed turn in ${conversationId} to complete`,
  )
  return { conversationId, firstTurn: settled.turn }
}
