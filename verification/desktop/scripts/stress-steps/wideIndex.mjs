import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { selectorFor } from "../lib/selectors.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"
import { unlockRequestedVault } from "../lib/vault.mjs"

export const plan = {
  knob: "wideIndexes",
  default: 1,
  what: "times the window is reloaded over more chats with long previews than one 64 KB frame holds: it opens one socket and keeps it, and the oldest of them, which only the observe walk names, opens from the list",
  after: 330,
}

const CHATS = 120
const PARALLEL = 8
const WATCH_MS = 8_000

export default async function wideIndexStep(run, step, failures) {
  const chats = []
  for (let index = 0; index < CHATS; index += 1) {
    const text = prompt(run, STRESS.reply, step, ` wide ${index} ${"w".repeat(460)}`)
    chats.push({
      conversationId: randomUUID(),
      text,
      title: `Wide s${run.knobs.seed} ${step.index} ${index}`,
    })
  }
  for (let start = 0; start < chats.length; start += PARALLEL) {
    await Promise.all(
      chats
        .slice(start, start + PARALLEL)
        .map(async ({ conversationId, text, title }) => {
          await run.client.conversation.create({ conversationId, agent: run.stack.agent })
          await run.client.conversation.submit(
            run.client.conversation.prepare(conversationId, text),
          )
          await settled(run, conversationId, new Set(), text, "completed", failures)
          await run.client.conversation.rename(conversationId, title)
        }),
    )
    if (failures.length) return
  }
  run.checked.push(...chats.map((chat) => chat.conversationId))

  const sockets = []
  const opened = (socket) => {
    if (new URL(socket.url()).pathname.endsWith("/session")) sockets.push(socket)
  }
  run.page.on("websocket", opened)
  try {
    await run.page.reload()
    await run.page
      .locator(selectorFor.sessionListRowFor(run.main.id))
      .waitFor({ timeout: 30_000 })
    await unlockRequestedVault(run.client, run.page)
    await run.page.waitForTimeout(WATCH_MS)
  } finally {
    run.page.off("websocket", opened)
  }
  if (sockets.length !== 1)
    failures.push(`the window opened ${sockets.length} sockets after a reload, not one`)
  if (sockets.some((socket) => socket.isClosed()))
    failures.push("the gateway closed the window's socket while it read the index")
  if (failures.length) return

  const oldest = chats[0]
  const listed = await waitFor(async () => {
    try {
      await openStressConversation(run.page, oldest.conversationId, oldest.title)
      return true
    } catch {
      return false
    }
  }, 30_000)
  if (!listed) failures.push(`the window's list never offered ${oldest.title}`)
  await openStressConversation(run.page, run.main.id, run.main.title)
}
