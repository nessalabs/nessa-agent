import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { selectorFor } from "../lib/selectors.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { prompt, settled } from "../lib/stress-shared.mjs"
import { unlockRequestedVault } from "../lib/vault.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "wideIndexes",
  default: 1,
  what: "times the window is reloaded over more chats with long previews than one 64 KB frame holds: it opens one socket and keeps it, and the oldest of them, which only the observe walk names, opens from the list",
  after: 330,
}

/** Chats this step adds. Each row's preview is near its 512-byte bound, so the
 * list frame is cut and one catalogue page of these is past one frame. */
const CHATS = 120
/** Chats seeded at once. */
const PARALLEL = 8
/** How long the window is watched for a second socket after it loads. */
const WATCH_MS = 8_000

/**
 * wideIndex: many chats whose rows are long, so the index is past
 * one frame both as a list and as one observe page. After a reload
 * the window opens exactly one socket and the gateway does not drop
 * it (the page used to be sent whole, the gateway closed the socket,
 * and the window flickered between Connecting and an error); the
 * oldest wide chat, past what the list carries, opens from the list
 */
export default async function wideIndexStep(run, step, failures) {
  const chats = []
  for (let index = 0; index < CHATS; index += 1) {
    // The reply echoes the prompt, so the row's preview is this long too.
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

  // The oldest is the last the newest-first list would reach: the window
  // names it only once the observe walk finished.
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
