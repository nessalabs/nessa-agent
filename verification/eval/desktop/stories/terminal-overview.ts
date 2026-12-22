import assert from "node:assert/strict"
import { gateway, story, waitFor } from "../../src/index.ts"
import {
  openScriptedGatewayPage,
  type ScriptedGatewayHandler,
} from "../pages/scripted-gateway.ts"

const CLAUDE_ID = `t_${"1".repeat(32)}`
const CODEX_ID = `t_${"2".repeat(32)}`
const OVERVIEW_LISTED = "[data-overview-listed]"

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

type TerminalInput = { readonly terminalId: unknown; readonly data: unknown }

function terminalHandler(inputs: TerminalInput[]): ScriptedGatewayHandler {
  return (method, params, _socket, emitEvent) => {
    if (method === "terminal.list") return { ok: true, payload: { terminals: TERMINALS } }
    if (method === "terminal.attach") {
      const { terminalId, viewId } = params
      const cols = typeof params.cols === "number" ? params.cols : 80
      const rows = typeof params.rows === "number" ? params.rows : 24
      const prompt =
        terminalId === CLAUDE_ID ? "Allow running cargo test? [y/n]" : "codex> working..."
      const emit = (message: Record<string, unknown>) =>
        emitEvent("terminal.output", {
          terminalId,
          viewId,
          message: JSON.stringify(message),
        })
      queueMicrotask(() => {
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
        emit({
          type: "frame",
          v: 1,
          seq: 1,
          cursor: { col: prompt.length, row: 0, visible: true },
          rows: [{ y: 0, cells: Array.from(prompt).map((ch) => [ch, 1, 0]) }],
          total: rows,
          scrollback: 0,
        })
      })
      return { ok: true, payload: {} }
    }
    if (method === "terminal.input") {
      inputs.push({ terminalId: params.terminalId, data: params.data })
      return { ok: true, payload: {} }
    }
    if (method.startsWith("terminal.")) return { ok: true, payload: {} }
    if (method === "apps.installed") return { ok: true, payload: { apps: [] } }
    return undefined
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
    const inputs: TerminalInput[] = []
    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now: () => 1_700_000_200_000,
      desktopHost: true,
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
        "agents.describe",
        "agents.list",
        "agents.subscribe",
        "agents.unsubscribe",
        "remote.list",
        "voice.status",
        "apps.installed",
      ],
      handle: terminalHandler(inputs),
    })
    try {
      const { page } = scripted
      await page.setViewportSize({ width: 1120, height: 800 })

      await waitFor(
        () => page.locator(`[data-terminal-row="${CLAUDE_ID}"]`).count(),
        (count) => count > 0,
        abort,
        "Claude terminal row to render in sidebar",
      )
      assert.ok(
        (await page
          .locator(`[data-terminal-row="${CLAUDE_ID}"] [data-agent="claude"]`)
          .count()) >= 1,
        "Claude terminal row carries Claude agent badge",
      )
      assert.ok(
        (await page
          .locator(`[data-terminal-row="${CODEX_ID}"] [data-agent="codex"]`)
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
      await waitFor(
        () => page.locator(".agents-overview-peek").count(),
        (count) => count === 0,
        abort,
        "the peek beside the list to go once the window is narrow",
      )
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
      const inputsBefore = inputs.length
      await page.keyboard.press("ArrowDown")
      await page.keyboard.press("ArrowUp")
      await waitFor(
        () => inputs.length,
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
        (await terminalPane.locator('[data-agent="claude"]').count()) >= 1,
        "opened terminal pane header displays Claude badge",
      )
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
