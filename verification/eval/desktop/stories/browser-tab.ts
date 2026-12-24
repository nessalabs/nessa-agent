import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"

const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const CONVERSATION_DOCK = ".workspace-conversation .workspace-dock"
const PANEL = "#workspace-panel"
const WINDOW_PREFIX = "Window: "

type WindowPanelSnapshot = {
  readonly open?: string
  readonly front?: { readonly id?: string; readonly plugin?: string }
  readonly tabs?: readonly { readonly id?: string; readonly plugin?: string }[]
}

type WindowReadResult = {
  readonly windows?: readonly { readonly panel?: WindowPanelSnapshot }[]
}

export default story(
  {
    rule: "BROWTAB-001",
    scenario: "browser-tab-open-hide-restore-and-close",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const page = opened.page

    const chatId = await createChatInWindow(
      page,
      client,
      agent,
      "open chat for browser tab check",
      "browser tab check ready",
      abort,
    )

    const panel = page.locator(PANEL)
    const pane = page.locator(FOCUSED_PANE)
    const field = panel.locator('[aria-label="Web address"]')
    const tab = panel.getByRole("tab", { name: "Browser", selected: true, exact: true })

    const readWindow = async (
      label: string,
      holds: (panelState: WindowPanelSnapshot | undefined) => boolean,
    ): Promise<WindowReadResult> => {
      const before = await client.calls.sessions.get({ conversationId: chatId })
      const seen = new Set(before.messages.map((message) => message.executionId))
      await agent.queueTurn({
        steps: [
          {
            do: "tool",
            title: "read_window",
            call: { server: "nessa-agents", tool: "read_window", arguments: {} },
            save: "window",
          },
          { do: "text", chunks: [WINDOW_PREFIX, "${window}"] },
          { do: "end" },
        ],
      })
      const dock = pane.locator(CONVERSATION_DOCK)
      await dock.getByRole("textbox", { name: "Message" }).first().fill(label)
      await dock.getByRole("button", { name: "Send" }).first().click()
      const view = await waitFor(
        () => client.calls.sessions.get({ conversationId: chatId }),
        (current) =>
          current.messages.some(
            (message) => !seen.has(message.executionId) && message.status === "completed",
          ),
        abort,
        `agent read_window turn (${label}) to complete`,
      )
      const turn = view.messages.find((message) => !seen.has(message.executionId))
      const text = (turn?.parts ?? []).map((part) => part.text ?? "").join("")
      const at = text.indexOf(WINDOW_PREFIX)
      assert.ok(at >= 0, `${label}: agent did not quote read_window output`)
      const parsed = JSON.parse(text.slice(at + WINDOW_PREFIX.length)) as WindowReadResult
      assert.ok(
        holds(parsed.windows?.[0]?.panel),
        `${label}: unexpected panel state ${JSON.stringify(parsed.windows?.[0]?.panel)}`,
      )
      return parsed
    }

    await pane.getByRole("button", { name: "Pane Actions", exact: true }).click()
    await page.getByRole("menuitem", { name: "Open Browser Tab" }).click()
    await waitFor(
      async () => (await field.count()) > 0 && (await field.isVisible()),
      (visible) => visible,
      abort,
      "Browser tab web address field to appear",
    )
    await waitFor(
      () => tab.count(),
      (count) => count > 0,
      abort,
      "selected Browser tab to appear",
    )
    const tabId = await tab.getAttribute("id")
    assert.ok(tabId, "Browser tab carries an id")

    const shown = await readWindow(
      "browser tab open",
      (panelState) =>
        panelState?.open === "open" && panelState.front?.plugin === "desktop-browser",
    )
    const widgetId = shown.windows?.[0]?.panel?.front?.id
    assert.ok(widgetId, "read_window reported front browser widget id")

    await page.keyboard.press("ControlOrMeta+Alt+KeyB")
    await waitFor(
      async () => (await field.count()) === 0 || !(await field.isVisible()),
      (hidden) => hidden,
      abort,
      "ControlOrMeta+Alt+KeyB to hide the browser tab",
    )
    await readWindow(
      "browser tab hidden",
      (panelState) => panelState?.open === "closed" && panelState.front?.id === widgetId,
    )

    await page.keyboard.press("ControlOrMeta+Alt+KeyB")
    await waitFor(
      async () => (await field.count()) > 0 && (await field.isVisible()),
      (visible) => visible,
      abort,
      "ControlOrMeta+Alt+KeyB to restore the browser tab",
    )
    assert.equal(
      await tab.getAttribute("id"),
      tabId,
      "showing the panel returns to the same browser tab",
    )

    await tab.focus()
    await page.keyboard.press("Delete")
    await waitFor(
      async () => (await field.count()) === 0 || !(await field.isVisible()),
      (hidden) => hidden,
      abort,
      "Delete on the focused Browser tab to close it",
    )
    await readWindow(
      "browser tab closed",
      (panelState) =>
        panelState?.open === "open" &&
        Array.isArray(panelState.tabs) &&
        !panelState.tabs.some((entry) => entry.id === widgetId),
    )

    assert.deepEqual(opened.errors(), [])
  },
)
