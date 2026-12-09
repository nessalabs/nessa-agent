import assert from "node:assert/strict"
import type { WebSocketRoute } from "playwright"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, story, waitFor } from "../../src/index.ts"

const FAKE_GATEWAY = "ws://127.0.0.1:7499"
const CLAUDE_ID = `t_${"1".repeat(32)}`
const CODEX_ID = `t_${"2".repeat(32)}`
const OVERVIEW_LISTED = "[data-overview-listed]"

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
  grants: [GRANT("conversation.read"), GRANT("credential.manage")],
  complete: true,
  methods: [
    "server.health",
    "channel.list",
    "conversation.subscribeList",
    "conversation.unsubscribe",
    "terminal.list",
    "terminal.attach",
    "terminal.focus",
    "terminal.fit",
    "terminal.detach",
    "terminal.input",
  ],
}

const TERMINALS = [
  {
    terminalId: CLAUDE_ID,
    title: "Claude",
    kind: "shell",
    requestId: "req-claude",
    folder: "/repo",
    shell: "/bin/zsh",
    runsOn: "here",
    startedAtMs: 1_700_000_000_000,
    state: "running",
    programStatus: {
      state: "blocked",
      kind: "permission",
      app: "claude-code",
      msg: "Allow running cargo test?",
      updatedAtMs: 1_700_000_200_000,
    },
  },
  {
    terminalId: CODEX_ID,
    title: "Codex",
    kind: "shell",
    requestId: "req-codex",
    folder: "/repo",
    shell: "/bin/zsh",
    runsOn: "here",
    startedAtMs: 1_700_000_000_000,
    state: "running",
    programStatus: {
      state: "working",
      progress: 40,
      app: "codex",
      msg: "Editing terminal-icon.tsx",
      updatedAtMs: 1_700_000_100_000,
    },
  },
]

function createTerminalGateway(seen: {
  inputs: { readonly terminalId: unknown; readonly data: unknown }[]
}) {
  return (socket: WebSocketRoute) => {
    const nonce = "term-overview-eval-nonce"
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
      if (frame.method === "conversation.subscribeList") {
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
              conversations: [],
              removed: [],
              complete: true,
              serverNowMs: 1_700_000_200_000,
            },
          }),
        )
        return
      }
      if (frame.method === "terminal.list") {
        send({ ok: true, payload: { terminals: TERMINALS } })
        return
      }
      if (frame.method === "terminal.attach") {
        const terminalId = frame.params?.terminalId
        const viewId = frame.params?.viewId
        const cols = typeof frame.params?.cols === "number" ? frame.params.cols : 80
        const rows = typeof frame.params?.rows === "number" ? frame.params.rows : 24
        send({ ok: true, payload: {} })
        const emit = (message: Record<string, unknown>) => {
          seq += 1
          socket.send(
            JSON.stringify({
              type: "event",
              event: "terminal.output",
              seq,
              stateVersion: 0,
              payload: { terminalId, viewId, message: JSON.stringify(message) },
            }),
          )
        }
        emit({
          type: "ready",
          v: 1,
          cols,
          rows,
          palette: {
            foreground: [230, 230, 230],
            background: [18, 18, 22],
            cursor: [230, 230, 230],
            indexed: Array.from({ length: 256 }, () => [180, 180, 180]),
          },
        })
        const prompt =
          terminalId === CLAUDE_ID
            ? "Allow running cargo test? [y/n]"
            : "codex> working..."
        emit({
          type: "frame",
          v: 1,
          seq: 1,
          cursor: { col: prompt.length, row: 0, visible: true },
          rows: [{ y: 0, cells: Array.from(prompt).map((ch) => [ch, 1, 0]) }],
          total: rows,
          scrollback: 0,
        })
        return
      }
      if (frame.method === "terminal.input") {
        seen.inputs.push({
          terminalId: frame.params?.terminalId,
          data: frame.params?.data,
        })
        send({ ok: true, payload: {} })
        return
      }
      send({ ok: true, payload: {} })
    })
  }
}

export default story(
  {
    rule: "TERMOVW-001",
    scenario: "terminal-agent-badges-overview-peek-narrow-pty-keys-and-pane-open",
    needs: ["world.local", "world.window.chromium"],
    world: { gateway: gateway.local() },
  },
  async ({ people, abort }) => {
    const baseWindow = await people.owner.window("chromium")
    const origin = new URL(baseWindow.page.url()).origin
    const browser = baseWindow.page.context().browser()
    assert.ok(browser, "browser available for terminal overview check")

    const seen = {
      inputs: [] as { readonly terminalId: unknown; readonly data: unknown }[],
    }
    const context = await browser.newContext({ viewport: { width: 1120, height: 800 } })
    const pageErrors: string[] = []
    try {
      const page = await context.newPage()
      page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`))
      page.on("console", (msg) => {
        if (msg.type() === "error") pageErrors.push(`console.error: ${msg.text()}`)
      })
      await page.routeWebSocket(`${FAKE_GATEWAY}/**`, createTerminalGateway(seen))
      await page.addInitScript(gatewayHost, {
        endpoint: FAKE_GATEWAY,
        credential: "test-token",
      })
      await page.goto(`${origin}/desktop.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })

      await waitFor(
        () => page.locator(`[data-terminal-row="${CLAUDE_ID}"]`).count(),
        (count) => count > 0,
        abort,
        "Claude terminal row to render in sidebar",
      )
      assert.ok(
        (await page
          .locator(`[data-terminal-row="${CLAUDE_ID}"] [data-terminal-agent="claude"]`)
          .count()) >= 1,
        "Claude terminal row carries Claude agent badge",
      )
      assert.ok(
        (await page
          .locator(`[data-terminal-row="${CODEX_ID}"] [data-terminal-agent="codex"]`)
          .count()) >= 1,
        "Codex terminal row carries Codex agent badge",
      )

      await page.keyboard.press("ControlOrMeta+Shift+KeyA")
      await waitFor(
        () => page.locator(OVERVIEW_LISTED).count(),
        (count) => count > 0,
        abort,
        "Agents overview to list terminals",
      )
      const overviewClaude = page.locator(`[data-overview-item="${CLAUDE_ID}"]`)
      const overviewCodex = page.locator(`[data-overview-item="${CODEX_ID}"]`)
      assert.equal(await overviewClaude.count(), 1, "Claude terminal listed in overview")
      assert.equal(await overviewCodex.count(), 1, "Codex terminal listed in overview")
      assert.equal(
        await overviewClaude.getAttribute("data-kind"),
        "needsYou",
        "blocked Claude terminal is in Needs you",
      )
      assert.equal(
        await overviewCodex.getAttribute("data-kind"),
        "working",
        "working Codex terminal is in Working",
      )

      await waitFor(
        () => page.locator('.agents-terminal-peek [data-slot="terminal"]').count(),
        (count) => count > 0,
        abort,
        "TerminalPeek to render in overview",
      )

      await page.setViewportSize({ width: 720, height: 800 })
      await overviewClaude.click()
      const inlinePeek = page.locator(
        '.agents-inline-peek .agents-terminal-peek-body [data-slot="terminal"]',
      )
      await waitFor(
        async () => (await inlinePeek.count()) > 0 && (await inlinePeek.isVisible()),
        (visible) => visible,
        abort,
        "narrow inline TerminalPeek to appear",
      )
      await inlinePeek.click()
      const inputsBefore = seen.inputs.length
      await page.keyboard.press("ArrowDown")
      await page.keyboard.press("ArrowUp")
      await waitFor(
        () => seen.inputs.length,
        (count) => count > inputsBefore,
        abort,
        "Arrow keys inside inline TerminalPeek to reach terminal.input",
      )
      const focusInsidePeek = await page.evaluate(() => {
        const body = document.querySelector(
          ".agents-inline-peek .agents-terminal-peek-body",
        )
        return Boolean(body && body.contains(document.activeElement))
      })
      assert.equal(
        focusInsidePeek,
        true,
        "Arrow keys inside inline TerminalPeek do not steal focus",
      )

      await overviewClaude.focus()
      await page.keyboard.press("Enter")
      const terminalPane = page.locator(
        '.workspace-terminal-pane[data-terminal-agent="claude"][data-program-state="blocked"]',
      )
      await waitFor(
        async () => (await terminalPane.count()) > 0 && (await terminalPane.isVisible()),
        (visible) => visible,
        abort,
        "Enter on Claude overview row to open terminal pane",
      )
      assert.ok(
        (await terminalPane.locator('[data-terminal-agent="claude"]').count()) >= 1,
        "opened terminal pane header displays Claude badge",
      )
      assert.deepEqual(
        pageErrors,
        [],
        "terminal overview logged no page or console errors",
      )
    } finally {
      await context.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
