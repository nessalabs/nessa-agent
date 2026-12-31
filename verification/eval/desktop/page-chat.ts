import { sendText } from "../src/client-steps.ts"
import type { CheckContext } from "../src/api.ts"
import { openChat } from "../turns/pages/chat.ts"
import { seedConversation, waitForTurn } from "../turns/turns.ts"
import { openPanel } from "./panel.ts"
import { end } from "./steps/artifacts.ts"

export const showPage = (artifactId: string, title: string) => ({
  do: "tool" as const,
  title: "Show a view",
  call: {
    server: "nessa-agents",
    tool: "show_view",
    arguments: {
      kind: "page",
      page: { artifactId, title, height: "medium" },
      actions: [{ id: "done", label: "Done", answer: "I am done counting." }],
      fallback: "A counter to tap.",
    },
  },
})

export async function openPageChat(
  { world, people, abort }: CheckContext,
  engine: "chromium" | "webkit",
) {
  const client = await people.owner.app()
  const kiro = world.agent("kiro")
  const { conversationId } = await seedConversation(
    client,
    (turn) => kiro.queueTurn(turn),
    "kiro",
    "seed page chat",
    abort,
  )
  const title = "Page chat"
  await client.sessions.rename({ sessionId: conversationId, title })
  const hostWindow = await people.owner.window(engine, {
    host: "desktop",
    keepsPagePolicy: true,
  })
  const window = hostWindow.page
  await openChat(window, conversationId)
  const { panel, errors } = await openPanel(window, world.gateway, title)

  const view = () => client.sessions.get({ sessionId: conversationId })
  const turnsNow = async () => new Set((await view()).messages.map((each) => each.turnId))
  const ask = async (text: string, steps: readonly unknown[]) => {
    await kiro.queueTurn({ steps: [...steps, end] } as Parameters<
      typeof kiro.queueTurn
    >[0])
    const known = await turnsNow()
    await sendText(client, conversationId, text)
    return waitForTurn(
      client,
      conversationId,
      known,
      text,
      abort,
      `the turn for “${text}”`,
    )
  }
  return {
    client,
    kiro,
    conversationId,
    title,
    window,
    panel,
    errors,
    view,
    turnsNow,
    ask,
    close: async () => {
      await panel.close()
      await hostWindow.close()
    },
  }
}
