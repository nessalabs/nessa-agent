import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import type { Page } from "playwright"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chatRow } from "../pages/rows.ts"

const CHAT_AREA = ".workspace-chat"
const MESSAGE = ".workspace-message"

type HandshakeEntry = {
  readonly socket: string
  readonly client: string | null
  readonly surface: {
    readonly kind: string | null
    readonly instance: string | null
  }
  answer:
    | { readonly ok: true; readonly principal: string | null }
    | { readonly ok: false; readonly code: string | null }
    | null
}

type Rect = {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

function insideHorizontalAndTop(inner: Rect, outer: Rect): boolean {
  return (
    inner.left >= outer.left - 0.5 &&
    inner.top >= outer.top - 0.5 &&
    inner.right <= outer.right + 0.5
  )
}

function readTranscript(page: Page) {
  return page.evaluate(
    ({ messageSel, chatSel }) => {
      const rect = (element: Element) => {
        const r = element.getBoundingClientRect()
        return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
      }
      const area = document.querySelector(chatSel)
      return {
        area: area ? rect(area) : null,
        messages: Array.from(document.querySelectorAll(messageSel)).map((element) => ({
          role: element.getAttribute("data-role"),
          text: (element.textContent ?? "").replace(/\s+/g, " ").trim(),
          rect: rect(element),
        })),
      }
    },
    { messageSel: MESSAGE, chatSel: CHAT_AREA },
  )
}

export default story(
  {
    rule: "GWWIN-001",
    scenario: "desktop-window-gateway-handshake-list-open-and-live-turn",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })

    const conversationId = randomUUID()
    const firstPrompt = "first gateway window message"
    const firstReply = "first gateway window reply"
    await agent.queueTurn({
      steps: [{ do: "text", chunks: [firstReply] }, { do: "end" }],
    })
    await client.conversation.create({ conversationId, agent: agent.kind })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, firstPrompt),
    )
    await waitFor(
      async () => {
        const view = await client.conversation.read(conversationId)
        return view.messages.some((message) => message.status === "completed")
      },
      (done) => done,
      abort,
      "initial gateway conversation turn to settle",
    )

    const { conversations } = await client.conversation.list({})
    const title = conversations.find(
      (each) => each.conversationId === conversationId,
    )?.title
    assert.ok(title, "gateway assigned a title to the conversation")

    const endpoint = served.url.replace(/^http/, "ws")
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for gateway window check")

    const handshakes: HandshakeEntry[] = []
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 } })
    const pageErrors: string[] = []
    try {
      const page = await context.newPage()
      page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`))
      page.on("console", (msg) => {
        if (msg.type() === "error") pageErrors.push(`console.error: ${msg.text()}`)
      })
      page.on("websocket", (socket) => {
        const pending = new Map<string, HandshakeEntry>()
        const parse = (raw: string | Buffer) => {
          try {
            return JSON.parse(typeof raw === "string" ? raw : raw.toString("utf8")) as {
              readonly id?: string
              readonly type?: string
              readonly method?: string
              readonly ok?: boolean
              readonly params?: {
                readonly client?: { readonly id?: string }
                readonly surface?: { readonly kind?: string; readonly instance?: string }
              }
              readonly payload?: { readonly principalId?: string }
              readonly error?: { readonly code?: string }
            }
          } catch {
            return null
          }
        }
        socket.on("framesent", ({ payload }) => {
          const frame = parse(payload)
          if (frame?.method !== "session.authenticate" || !frame.id) return
          const entry: HandshakeEntry = {
            socket: socket.url(),
            client: frame.params?.client?.id ?? null,
            surface: {
              kind: frame.params?.surface?.kind ?? null,
              instance: frame.params?.surface?.instance ?? null,
            },
            answer: null,
          }
          pending.set(frame.id, entry)
          handshakes.push(entry)
        })
        socket.on("framereceived", ({ payload }) => {
          const frame = parse(payload)
          const entry =
            frame?.type === "res" && frame.id ? pending.get(frame.id) : undefined
          if (!entry || !frame) return
          entry.answer = frame.ok
            ? { ok: true, principal: frame.payload?.principalId ?? null }
            : { ok: false, code: frame.error?.code ?? null }
        })
      })

      await page.addInitScript(gatewayHost, { endpoint, credential })
      await page.goto(`${origin}/desktop.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })

      const row = chatRow(page, conversationId).first()
      await waitFor(
        () => row.count(),
        (count) => count > 0,
        abort,
        "desktop window to list gateway conversation",
      )
      assert.ok((await row.innerText()).includes(title), "listed row displays title")

      await waitFor(
        () => handshakes.some((entry) => entry.answer !== null),
        (done) => done,
        abort,
        "window socket handshake to complete",
      )
      const hostUrl = new URL(endpoint)
      assert.ok(handshakes.length >= 1, "at least one handshake observed")
      for (const entry of handshakes) {
        const socketUrl = new URL(entry.socket)
        assert.equal(socketUrl.protocol, hostUrl.protocol)
        assert.equal(socketUrl.host, hostUrl.host)
        assert.equal(entry.client, "nessa-panel")
        assert.equal(entry.surface.kind, "desktop")
        assert.ok(entry.surface.instance && entry.surface.instance.length > 0)
        assert.deepEqual(entry.answer, { ok: true, principal: "surface:nessa-panel" })
      }

      await row.click()
      await waitFor(
        async () => {
          const state = await readTranscript(page)
          const [user, reply] = state.messages.slice(-2)
          return (
            user?.role === "user" &&
            user.text === firstPrompt &&
            reply?.role === "agent" &&
            reply.text === firstReply &&
            state.area !== null &&
            insideHorizontalAndTop(user.rect, state.area) &&
            insideHorizontalAndTop(reply.rect, state.area)
          )
        },
        (drawn) => drawn,
        abort,
        "opened transcript to draw initial user message and agent reply inside chat area",
      )

      const secondPrompt = "live follow-up from external client"
      const secondReply = "live follow-up reply without reload"
      const beforeLive = await client.conversation.read(conversationId)
      const seenBeforeLive = new Set(
        beforeLive.messages.map((message) => message.executionId),
      )
      await agent.queueTurn({
        steps: [{ do: "text", chunks: [secondReply] }, { do: "end" }],
      })
      await client.conversation.submit(
        client.conversation.prepare(conversationId, secondPrompt),
      )
      await waitFor(
        async () => {
          const view = await client.conversation.read(conversationId)
          return view.messages.some(
            (message) =>
              !seenBeforeLive.has(message.executionId) && message.status === "completed",
          )
        },
        (done) => done,
        abort,
        "external live turn to settle on gateway",
      )

      await waitFor(
        async () => {
          const state = await readTranscript(page)
          const [user, reply] = state.messages.slice(-2)
          return (
            user?.role === "user" &&
            user.text === secondPrompt &&
            reply?.role === "agent" &&
            reply.text === secondReply &&
            state.area !== null &&
            insideHorizontalAndTop(user.rect, state.area) &&
            insideHorizontalAndTop(reply.rect, state.area)
          )
        },
        (drawn) => drawn,
        abort,
        "live external turn to render in open transcript without reload",
      )
      assert.deepEqual(pageErrors, [], "gateway window logged no page or console errors")
    } finally {
      await context.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
