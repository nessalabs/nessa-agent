import assert from "node:assert/strict"
import type { Page, WebSocketRoute } from "playwright"
import agentsDescribed from "../../../../protocol/defaults/agents-described.json" with { type: "json" }
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, story, waitFor } from "../../src/index.ts"
import { workPermissions } from "../../src/permissions.ts"

const FAKE_GATEWAY = "ws://127.0.0.1:7499"
const CONVERSATION_ID = "11111111-1111-4111-8111-111111111111"
const TITLE = "Unread conversation"
const UNREAD_COPY = "Nessa couldn’t read this chat just now."
const UNCONFIRMED_COPY = "Nessa couldn’t confirm this just now."

const CHAT_AREA = ".workspace-chat"
const TRANSCRIPT_NOTE = '.workspace-transcript-note[role="status"]'
const TRANSCRIPT_NOTE_TEXT = ".workspace-transcript-note p"
const OVERVIEW = ".agents-overview"
const OVERVIEW_ENTRY = ".workspace-sidebar .agents-overview-entry"
const OVERVIEW_ITEM = "[data-overview-item]"
const OVERVIEW_PEEK = ".agents-overview-peek"
const INLINE_PEEK = ".agents-inline-peek"
const PEEK_FAILURE = '.agents-peek-failure[role="status"]'

const GRANT = (action: string) => ({
  action,
  resource: { organizationId: "personal", id: "gateway" },
})

const SESSION_READY = {
  version: 1,
  gatewayId: "gateway",
  buildVersion: "0.2.1",
  principalId: "owner",
  organizationId: "personal",
  membershipId: "membership",
  credentialId: "owner-credential",
  audienceId: "gateway",
  expiresAt: 2_000_000_000,
  grants: [
    GRANT("conversation.read"),
    ...workPermissions.map(GRANT),
    GRANT("server.read"),
    GRANT("credential.manage"),
  ],
  complete: true,
  methods: [
    "server.health",
    "workspace.publish",
    "channel.list",
    "apps.installed",
    "terminal.list",
    "remote.list",
    "voice.status",
    "agents.describe",
    "agents.list",
    "agents.subscribe",
    "agents.unsubscribe",
    "conversation.subscribe",
    "conversation.subscribeList",
    "conversation.unsubscribe",
  ],
}

const LISTED = {
  conversationId: CONVERSATION_ID,
  title: TITLE,
  preview: "still going",
  createdAtMs: 1_700_000_000_000,
  updatedAtMs: 1_700_000_100_000,
  running: true,
  archived: false,
}

const AGENTS_LIST = {
  defaultAgent: "claude",
  nativeHooks: { claude: "off", codex: "off" },
  catalog: { revision: 1, source: "baseline", overrideState: "none" },
  snapshotId: 1,
  gatewayEpoch: "0123456789abcdef0123456789abcdef",
  launchSources: [],
  runtimes: [],
  agents: [
    {
      agent: "claude",
      launchSource: "default",
      defaultModel: "claude-sonnet-5",
      models: [
        {
          modelId: "claude-sonnet-5",
          displayName: "Claude Sonnet 5",
          maxContextWindowTokens: 200000,
          reasoning: true,
          imageInput: true,
          approvalModes: [
            {
              id: "ask",
              name: "Provider asks",
              description: "The provider requests approval where required.",
            },
          ],
          effortLevels: [],
          fastMode: false,
        },
      ],
    },
  ],
}

type Rect = {
  readonly left: number
  readonly top: number
  readonly right: number
  readonly bottom: number
}

function inside(inner: Rect, outer: Rect): boolean {
  return (
    inner.left >= outer.left - 0.5 &&
    inner.top >= outer.top - 0.5 &&
    inner.right <= outer.right + 0.5 &&
    inner.bottom <= outer.bottom + 0.5
  )
}

function createUnreadGateway(seen: { reads: number; unexpected: string[] }) {
  return (socket: WebSocketRoute) => {
    const nonce = "unread-eval-nonce"
    let seq = 1
    let subscriptions = 0
    socket.send(
      JSON.stringify({
        type: "event",
        event: "session.challenge",
        seq: 1,
        stateVersion: 0,
        payload: { minVersion: 1, maxVersion: 1, nonce, expiresAt: 2_000_000_000 },
      }),
    )
    socket.onMessage((raw) => {
      let frame: {
        readonly id?: unknown
        readonly method?: string
        readonly params?: Record<string, unknown>
      }
      try {
        frame = JSON.parse(String(raw)) as typeof frame
      } catch {
        return
      }
      if (!frame || typeof frame.id !== "string") return
      const send = (result: Record<string, unknown>) =>
        socket.send(JSON.stringify({ type: "res", id: frame.id, ...result }))
      if (frame.method === "session.authenticate") {
        send(
          frame.params?.nonce === nonce
            ? { ok: true, payload: SESSION_READY }
            : { ok: false, error: { code: "unauthorized", message: "nonce" } },
        )
        return
      }
      if (frame.method === "server.health") {
        send({ ok: true, payload: { ok: true, runtimeStatus: "ready", uptimeMs: 1 } })
        return
      }
      if (frame.method === "channel.list") {
        send({ ok: true, payload: { channels: [], complete: true } })
        return
      }
      if (frame.method === "apps.installed") {
        send({ ok: true, payload: { apps: [] } })
        return
      }
      if (frame.method === "conversation.subscribeList") {
        const archived = frame.params?.archived === true
        subscriptions += 1
        const subscriptionId = String(subscriptions)
        send({ ok: true, payload: { subscriptionId } })
        seq += 1
        socket.send(
          JSON.stringify({
            type: "event",
            event: "conversation.listed",
            seq,
            stateVersion: 0,
            payload: {
              subscriptionId,
              replace: true,
              conversations: archived ? [] : [{ ...LISTED, archived }],
              removed: [],
              complete: true,
              serverNowMs: 1_700_000_200_000,
            },
          }),
        )
        return
      }
      if (frame.method === "conversation.unsubscribe") {
        send({ ok: true, payload: {} })
        return
      }
      if (frame.method === "conversation.subscribe") {
        seen.reads += 1
        if (frame.params?.conversationId !== CONVERSATION_ID) {
          seen.unexpected.push(
            `conversation.subscribe ${String(frame.params?.conversationId)}`,
          )
        }
        send({
          ok: false,
          error: {
            code: "temporarily_unavailable",
            message: "temporarily_unavailable",
          },
        })
        return
      }
      if (frame.method === "workspace.publish") {
        send({ ok: true, payload: { revision: frame.params?.revision, applied: true } })
        return
      }
      if (frame.method === "terminal.list") {
        send({ ok: true, payload: { terminals: [] } })
        return
      }
      if (frame.method === "accountKey.status") {
        send({ ok: false, error: { code: "not_available", message: "not_available" } })
        return
      }
      if (frame.method === "remote.list") {
        send({ ok: true, payload: { items: [] } })
        return
      }
      if (frame.method === "voice.status") {
        send({ ok: true, payload: { keySaved: false, model: "gpt-realtime" } })
        return
      }
      if (frame.method === "agents.describe") {
        send({ ok: true, payload: agentsDescribed })
        return
      }
      if (frame.method === "agents.list") {
        send({ ok: true, payload: AGENTS_LIST })
        return
      }
      if (frame.method === "agents.subscribe") {
        subscriptions += 1
        const subscriptionId = String(subscriptions)
        send({ ok: true, payload: { subscriptionId } })
        seq += 1
        socket.send(
          JSON.stringify({
            type: "event",
            event: "agents.listed",
            seq,
            stateVersion: 0,
            payload: { subscriptionId, catalog: AGENTS_LIST },
          }),
        )
        return
      }
      if (frame.method === "agents.unsubscribe") {
        send({
          ok: true,
          payload: { subscriptionId: String(frame.params?.subscriptionId ?? "") },
        })
        return
      }
      seen.unexpected.push(frame.method ?? "frame")
      send({ ok: false, error: { code: "invalid_request", message: "not this check" } })
    })
  }
}

async function openAgents(page: Page, sidebarOpen: boolean): Promise<void> {
  const entry = page.locator(OVERVIEW_ENTRY)
  if (sidebarOpen && (await entry.count()) === 1 && (await entry.isVisible())) {
    await entry.click()
    return
  }
  await page.keyboard.press("ControlOrMeta+Shift+KeyA")
}

export default story(
  {
    rule: "UNREAD-001",
    scenario: "unreadable-conversation-transcript-note-and-overview-peek",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const baseWindow = await people.owner.window("chromium")
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for unread conversation check")

    const widths: readonly {
      readonly width: number
      readonly peek: "beside" | "beneath"
    }[] = [
      { width: 1440, peek: "beside" },
      { width: 700, peek: "beneath" },
    ]

    for (const { width, peek } of widths) {
      const seen = { reads: 0, unexpected: [] as string[] }
      const pageErrors: string[] = []
      const context = await browser.newContext({ viewport: { width, height: 900 } })
      try {
        await context.routeWebSocket(`${FAKE_GATEWAY}/**`, createUnreadGateway(seen))
        const page = await context.newPage()
        page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`))
        page.on("console", (msg) => {
          if (msg.type() === "error") pageErrors.push(`console.error: ${msg.text()}`)
        })
        await page.addInitScript(gatewayHost, {
          endpoint: FAKE_GATEWAY,
          credential: "fixture-only",
        })
        await page.goto(`${origin}/desktop.html`, {
          waitUntil: "domcontentloaded",
          timeout: 60_000,
        })

        await waitFor(
          () => page.locator(TRANSCRIPT_NOTE).count(),
          (count) => count > 0,
          abort,
          `transcript unread note to appear at ${width}px`,
        )

        const note = await page.evaluate(
          ({ noteSel, textSel, chatSel }) => {
            const rect = (element: Element) => {
              const r = element.getBoundingClientRect()
              return { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
            }
            const status = document.querySelector(noteSel)
            const area = document.querySelector(chatSel)
            return {
              text: document.querySelector(textSel)?.textContent ?? null,
              note: status ? rect(status) : null,
              chat: area ? rect(area) : null,
            }
          },
          { noteSel: TRANSCRIPT_NOTE, textSel: TRANSCRIPT_NOTE_TEXT, chatSel: CHAT_AREA },
        )
        assert.equal(note.text, UNREAD_COPY, `transcript note at ${width}px`)
        assert.notEqual(note.text, UNCONFIRMED_COPY)
        assert.ok(note.note && note.chat, "transcript note and chat area measured")
        assert.ok(inside(note.note, note.chat), "transcript note sits inside chat area")
        assert.ok(seen.reads >= 1, "gateway received conversation.subscribe attempt")

        await openAgents(page, peek === "beside")
        await waitFor(
          () => page.locator(OVERVIEW).count(),
          (count) => count > 0,
          abort,
          `Agents overview to open at ${width}px`,
        )
        const failureContainer = peek === "beside" ? OVERVIEW_PEEK : INLINE_PEEK
        if (peek === "beneath") {
          await page.locator(OVERVIEW_ITEM).first().click()
        }
        const peekStatus = page.locator(`${failureContainer} ${PEEK_FAILURE}`)
        await waitFor(
          () => peekStatus.count(),
          (count) => count > 0,
          abort,
          `Agents ${peek} peek unread status to appear`,
        )
        const peekText = await peekStatus.innerText()
        assert.equal(peekText, UNREAD_COPY, `Agents ${peek} peek copy`)
        assert.notEqual(peekText, UNCONFIRMED_COPY)
        assert.deepEqual(seen.unexpected, [], "no unexpected gateway methods called")
        assert.deepEqual(pageErrors, [], `no page/console errors at ${width}px`)
      } finally {
        await context.close()
      }
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
