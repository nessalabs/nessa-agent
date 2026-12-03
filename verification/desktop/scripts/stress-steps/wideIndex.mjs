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
  what: "times the window is reloaded over more chats with long previews than one 64 KB frame holds: it opens one socket and keeps it, the list comes as a replay in several frames, the oldest chat opens from the list, and a rename after it is one small frame naming that chat, with no catalogue walk",
  after: 330,
}

/** Chats this step adds. Each row's preview is near its 512-byte bound, so the
 * list frame is cut and one catalogue page of these is past one frame. */
const CHATS = 120
/** Chats seeded at once. */
const PARALLEL = 8
/** How long the window is watched for a second socket after it loads. */
const WATCH_MS = 8_000
/** The most a rename's list frame may take on the socket. */
const CHANGE_BYTES = 4_096

/**
 * wideIndex: many chats whose rows are long, so the index is past
 * one frame both as a list and as one observe page. After a reload
 * the window opens exactly one socket and the gateway does not drop
 * it (the page used to be sent whole, the gateway closed the socket,
 * and the window flickered between Connecting and an error). The
 * list arrives as a replay cut into frames, the first replacing and
 * the last complete; the oldest wide chat opens from the list; a
 * rename then sends one frame with that row alone, and the window
 * never walks `conversation.observe`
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
  const listed = []
  const asked = []
  const opened = (socket) => {
    if (!new URL(socket.url()).pathname.endsWith("/session")) return
    sockets.push(socket)
    socket.on("framereceived", ({ payload }) => {
      const frame = parsed(payload)
      if (frame?.event === "conversation.listed")
        listed.push({ bytes: payload.length, payload: frame.payload })
    })
    socket.on("framesent", ({ payload }) => {
      const frame = parsed(payload)
      if (frame?.method) asked.push(frame.method)
    })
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
  const replay = listed.slice(0, listed.findIndex((frame) => frame.payload.complete) + 1)
  if (replay.length < 2 || !replay[0].payload.replace)
    failures.push(
      `the list over ${CHATS} wide chats came in ${replay.length} frames, not a replay of several starting with replace`,
    )
  if (replay.slice(1).some((frame) => frame.payload.replace))
    failures.push("a frame after the first of the replay said replace")
  if (sockets.length !== 1)
    failures.push(`the window opened ${sockets.length} sockets after a reload, not one`)
  if (sockets.some((socket) => socket.isClosed()))
    failures.push("the gateway closed the window's socket while it read the index")
  if (failures.length) return

  const oldest = chats[0]
  const found = await waitFor(async () => {
    try {
      await openStressConversation(run.page, oldest.conversationId, oldest.title)
      return true
    } catch {
      return false
    }
  }, 30_000)
  if (!found) failures.push(`the window's list never offered ${oldest.title}`)
  await openStressConversation(run.page, run.main.id, run.main.title)

  const renamed = chats[1]
  const title = `${renamed.title} renamed`
  const before = listed.length
  await run.client.conversation.rename(renamed.conversationId, title)
  const shown = await waitFor(
    async () =>
      (await run.page
        .locator(selectorFor.sessionListRowFor(renamed.conversationId))
        .filter({ hasText: title })
        .count()) > 0,
    15_000,
  )
  if (!shown) failures.push("the window never showed the renamed wide chat's title")
  const change = listed.slice(before)
  const named = change.flatMap((frame) =>
    frame.payload.conversations.map((row) => row.conversationId),
  )
  const bytes = change.reduce((sum, frame) => sum + frame.bytes, 0)
  if (
    !named.includes(renamed.conversationId) ||
    change.some((frame) => frame.payload.replace)
  )
    failures.push("the rename did not come as a change frame naming the renamed chat")
  if (bytes > CHANGE_BYTES)
    failures.push(`the rename's list frames took ${bytes} bytes, past ${CHANGE_BYTES}`)
  if (asked.includes("conversation.observe"))
    failures.push("the window walked conversation.observe for its list")
  renamed.title = title
}

function parsed(text) {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}
