import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { WebSocket as PlaywrightWebSocket } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const CHATS = 120
const CHANGE_BYTES = 4_096

type ListedFrame = {
  readonly bytes: number
  readonly payload: {
    readonly followId?: string
    readonly whole?: boolean
    readonly more?: boolean
    readonly change?: {
      readonly rows?: readonly { readonly conversationId: string }[]
    }
  }
}

function parseFrame(raw: string | Buffer):
  | {
      readonly event?: string
      readonly method?: string
      readonly params?: { readonly followId?: string }
      readonly payload?: unknown
    }
  | undefined {
  try {
    return JSON.parse(typeof raw === "string" ? raw : raw.toString("utf8")) as {
      readonly event?: string
      readonly method?: string
      readonly params?: { readonly followId?: string }
      readonly payload?: unknown
    }
  } catch {
    return undefined
  }
}

export default story(
  {
    rule: "WIDEIDX-001",
    scenario: "wide-index-replay-frames-oldest-open-and-small-rename-delta",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium")
    const page = opened.page

    const mainId = await createChatInWindow(
      page,
      client,
      agent,
      "open main chat for wide index check",
      "wide index main ready",
      abort,
    )

    const chats = Array.from({ length: CHATS }, (_, index) => ({
      conversationId: randomUUID(),
      text: `wide index ${index} ${"w".repeat(460)}`,
      title: `Wide chat ${index}`,
    }))

    for (const { conversationId, text, title } of chats) {
      await newChat(client, { conversationId, agent: agent.kind })
      await agent.queueTurn({
        steps: [{ do: "text", chunks: [text] }, { do: "end" }],
      })
      await sendText(client, conversationId, text)
      await waitFor(
        async () => {
          const view = await client.calls.sessions.get({ conversationId })
          return view.messages.some((message) => message.status === "completed")
        },
        (done) => done,
        abort,
        `wide chat ${title} to settle`,
      )
      await client.calls.sessions.rename({ conversationId, title })
    }

    const sockets: PlaywrightWebSocket[] = []
    const listed: ListedFrame[] = []
    let listFollow: string | undefined
    const asked: string[] = []
    const order: string[] = []
    const onWebSocket = (socket: PlaywrightWebSocket) => {
      if (!new URL(socket.url()).pathname.endsWith("/session")) return
      sockets.push(socket)
      socket.on("framereceived", ({ payload }) => {
        const frame = parseFrame(payload)
        if (frame?.event === "follows.changed") {
          const bytes =
            typeof payload === "string" ? Buffer.byteLength(payload) : payload.byteLength
          const data = (frame.payload ?? {}) as ListedFrame["payload"]
          if (!data.followId || data.followId !== listFollow) return
          listed.push({ bytes, payload: data })
          if (!data.more) order.push("whole list")
        }
      })
      socket.on("framesent", ({ payload }) => {
        const frame = parseFrame(payload)
        if (!frame?.method) return
        if (frame.method === "conversation.followList")
          listFollow = frame.params?.followId
        asked.push(frame.method)
        order.push(frame.method)
      })
    }

    page.on("websocket", onWebSocket)
    try {
      await page.reload()
      await waitFor(
        () => chatRow(page, mainId).count(),
        (count) => count > 0,
        abort,
        "main chat row to render after reload",
      )
      await waitFor(
        () => listed.some((frame) => !frame.payload.more),
        (complete) => complete,
        abort,
        "the first copy of the list to be whole",
      )
    } finally {
      page.off("websocket", onWebSocket)
    }

    const completeIndex = listed.findIndex((frame) => !frame.payload.more)
    const replay = listed.slice(0, completeIndex + 1)
    assert.ok(
      replay.length >= 2 && replay[0]?.payload.whole === true,
      `wide index replay came in ${replay.length} frame(s), expected >= 2 starting with whole`,
    )
    assert.ok(
      !replay.slice(1).some((frame) => frame.payload.whole === true),
      "frames after the first replay frame do not start again",
    )
    const channelReads = asked.filter((method) => method === "channel.list").length
    assert.equal(channelReads, 1, "window reads channels once on load")
    assert.ok(
      order.indexOf("channel.list") <= order.indexOf("whole list"),
      "window requests channels alongside the list before completion",
    )
    assert.equal(sockets.length, 1, "reload opens one session socket")
    assert.ok(
      !sockets.some((socket) => socket.isClosed()),
      "gateway keeps the session socket open while reading the index",
    )

    const oldest = chats[0]
    await waitFor(
      () => chatRow(page, oldest.conversationId).count(),
      (count) => count > 0,
      abort,
      `oldest wide chat ${oldest.title} to appear in the list`,
    )
    await chatRow(page, oldest.conversationId).first().click()
    await chatRow(page, mainId).first().click()

    const renamed = chats[1]
    const updatedTitle = `${renamed.title} renamed`
    const before = listed.length
    await client.calls.sessions.rename({
      conversationId: renamed.conversationId,
      title: updatedTitle,
    })
    await waitFor(
      () =>
        chatRow(page, renamed.conversationId).filter({ hasText: updatedTitle }).count(),
      (count) => count > 0,
      abort,
      "renamed wide chat title to appear in the window",
    )

    const change = listed.slice(before)
    const named = change.flatMap((frame) =>
      (frame.payload.change?.rows ?? []).map((row) => row.conversationId),
    )
    const bytes = change.reduce((sum, frame) => sum + frame.bytes, 0)
    assert.ok(
      named.includes(renamed.conversationId) &&
        !change.some((frame) => frame.payload.whole === true),
      "rename arrives as a delta frame naming the renamed chat",
    )
    assert.ok(
      bytes <= CHANGE_BYTES,
      `rename list frames took ${bytes} bytes, past ${CHANGE_BYTES}`,
    )
    assert.ok(
      !asked.includes("conversation.observe"),
      "window does not walk conversation.observe for its list",
    )

    assert.deepEqual(opened.errors(), [])
  },
)
