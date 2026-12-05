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
  what: "times the window is reloaded over more chats with long previews than one 64 KB frame holds: it opens one socket and keeps it, the list comes as a replay in several frames, the oldest chat opens from the list, and a rename after it is one small frame naming that chat, with no catalogue walk; the channels are read once, alongside the list",
  after: 330,
}

const CHATS = 120
const PARALLEL = 8
const WATCH_MS = 8_000
const CHANGE_BYTES = 4_096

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
  const listed = []
  const asked = []
  const order = []
  const opened = (socket) => {
    if (!new URL(socket.url()).pathname.endsWith("/session")) return
    sockets.push(socket)
    socket.on("framereceived", ({ payload }) => {
      const frame = parsed(payload)
      if (frame?.event === "conversation.listed") {
        listed.push({ bytes: payload.length, payload: frame.payload })
        if (frame.payload?.complete) order.push("whole list")
      }
    })
    socket.on("framesent", ({ payload }) => {
      const frame = parsed(payload)
      if (!frame?.method) return
      asked.push(frame.method)
      order.push(frame.method)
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
  const channelReads = asked.filter((method) => method === "channel.list").length
  if (channelReads !== 1)
    failures.push(`the window read its channels ${channelReads} times on load, not once`)
  if (order.indexOf("channel.list") > order.indexOf("whole list"))
    failures.push("the window asked for its channels only after the whole list came")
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
