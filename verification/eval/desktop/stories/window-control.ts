import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { WINDOW_CONTROL_AUDIT, auditRecords, type AuditRecord } from "../records/audit.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const PANE = "[data-pane-key]"
const FOCUSED_PANE = "[data-pane-key][data-pane-focused]"
const CONVERSATION_DOCK = ".workspace-conversation .workspace-dock"
const SIDEBAR = "#workspace-sidebar"
const PANEL = "#workspace-panel"
const OVERVIEW = ".agents-overview"

type ControlAnswer = {
  readonly changed?: boolean
  readonly error?: string
  readonly window?: {
    readonly you?: { readonly shown?: boolean; readonly pane?: number }
    readonly windows?: readonly {
      readonly sidebar?: string
      readonly panes?: readonly {
        readonly focused?: boolean
        readonly threadId?: string
      }[]
    }[]
  }
}

export default story(
  {
    rule: "WINCTRL-001",
    scenario: "agent-window-control-and-audit",
    needs: ["world.local", "world.window.chromium", "agent.mock", "records.read"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [auditRecords],
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const agent = world.agent("codex")
    const window = await people.owner.window("chromium")
    const page = window.page

    const mainId = await createChatInWindow(
      page,
      client,
      agent,
      "open main chat for window control",
      "main window control ready",
      abort,
    )

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["secondary chat ready"] }, { do: "end" }],
    })
    const otherCreated = await newChat(client, { agent: agent.kind })
    const otherId = otherCreated.conversationId
    await sendText(client, otherId, "prepare secondary chat")
    await waitFor(
      async () => {
        const view = await client.calls.sessions.get({ conversationId: otherId })
        return view.messages.at(-1)?.status === "completed"
      },
      (done) => done,
      abort,
      "secondary chat turn to complete",
    )

    const panesCount = () => page.locator(PANE).count()
    const ariaHidden = (selector: string) =>
      page.evaluate(
        (css) => document.querySelector(css)?.getAttribute("aria-hidden") ?? null,
        selector,
      )
    const waitPanes = (expected: number, what: string) =>
      waitFor(panesCount, (count) => count === expected, abort, what)

    let controlPane: number | undefined
    const askControl = async (
      tool: string,
      args: Record<string, unknown>,
      options: { readonly covered?: boolean } = {},
    ): Promise<ControlAnswer> => {
      const before = await client.calls.sessions.get({ conversationId: mainId })
      const seen = new Set(before.messages.map((message) => message.executionId))
      await agent.queueTurn({
        steps: [
          {
            do: "tool",
            title: tool,
            call: { server: "nessa-agents", tool, arguments: args },
            save: "controlled",
            keepErrors: true,
          },
          { do: "text", chunks: ["Controlled: ${controlled}"] },
          { do: "end" },
        ],
      })
      const promptText = `run ${tool}`
      if (options.covered) {
        await sendText(client, mainId, promptText)
      } else {
        const count = await panesCount()
        const pane =
          controlPane !== undefined && controlPane <= count
            ? page.locator(PANE).nth(controlPane - 1)
            : page.locator(FOCUSED_PANE)
        const dock = pane.locator(CONVERSATION_DOCK)
        await dock.getByRole("textbox", { name: "Message" }).first().fill(promptText)
        await dock.getByRole("button", { name: "Send" }).first().click()
      }
      const view = await waitFor(
        () => client.calls.sessions.get({ conversationId: mainId }),
        (current) =>
          current.messages.some(
            (message) => !seen.has(message.executionId) && message.status === "completed",
          ),
        abort,
        `window control tool ${tool} to complete`,
      )
      const turn = view.messages.find(
        (message) => !seen.has(message.executionId) && message.status === "completed",
      )
      assert.ok(turn, `${tool} turn completed`)
      const reply = (turn.parts ?? []).map((part) => part.text ?? "").join("")
      const prefix = "Controlled: "
      const at = reply.indexOf(prefix)
      assert.ok(at >= 0, `${tool} reply carries Controlled prefix: ${reply}`)
      const parsed = JSON.parse(reply.slice(at + prefix.length)) as ControlAnswer
      controlPane = parsed.window?.you?.shown ? parsed.window.you.pane : undefined
      return parsed
    }

    let said = await askControl("arrange_window", { sidebar: "closed" })
    assert.equal(said.window?.windows?.[0]?.sidebar, "closed")
    await waitFor(
      () => ariaHidden(SIDEBAR),
      (hidden) => hidden === "true",
      abort,
      "arrange_window to hide sidebar",
    )

    said = await askControl("open_thread", { threadId: otherId, where: "beside" })
    assert.equal(said.changed, true)
    await waitPanes(2, "open_thread beside to show 2 panes")

    said = await askControl("arrange_window", { panel: "open" })
    assert.equal(said.changed, true)
    await waitFor(
      () => ariaHidden(PANEL),
      (hidden) => hidden !== "true",
      abort,
      "arrange_window to show right panel",
    )

    said = await askControl("arrange_window", { sidebar: "closed" })
    assert.equal(said.changed, false)

    said = await askControl("arrange_window", { sidebar: "open", panel: "closed" })
    assert.equal(said.changed, true)
    await waitFor(
      () => ariaHidden(SIDEBAR),
      (hidden) => hidden !== "true",
      abort,
      "arrange_window to unfold sidebar",
    )
    await waitFor(
      () => ariaHidden(PANEL),
      (hidden) => hidden === "true",
      abort,
      "arrange_window to hide right panel",
    )

    await askControl("arrange_window", { view: "agents" })
    await waitFor(
      () => page.locator(OVERVIEW).count(),
      (count) => count === 1,
      abort,
      "arrange_window to show Agents overview",
    )

    await askControl("arrange_window", { view: "panes" }, { covered: true })
    await waitPanes(2, "arrange_window panes to restore 2 panes")

    said = await askControl("show_panel_tab", { plugin: "stress", id: "no-such-tab" })
    assert.equal(said.error, "tab_not_found")

    said = await askControl("focus_pane", { threadId: mainId })
    const focused = said.window?.windows?.[0]?.panes?.find((pane) => pane.focused)
    assert.equal(focused?.threadId, mainId)

    said = await askControl("close_pane", { threadId: otherId })
    assert.equal(said.changed, true)
    await waitPanes(1, "close_pane to return to 1 pane")

    said = await askControl("close_pane", { threadId: otherId })
    assert.equal(said.error, "not_on_screen")

    const records = await world.records.read<AuditRecord>(WINDOW_CONTROL_AUDIT)
    const closes = records
      .map((row) => row.value)
      .filter((record) => {
        const action = record.action as
          { readonly kind?: string; readonly conversationId?: string } | undefined
        return action?.kind === "close_pane" && action.conversationId === otherId
      })
    const outcomes = closes.filter((record) => record.phase === "outcome")
    assert.ok(
      closes.filter((record) => record.phase === "requested").length >= 1,
      "window-control audit recorded close_pane request",
    )
    assert.ok(
      outcomes.some(
        (record) =>
          (record.outcome as { readonly outcome?: string } | undefined)?.outcome ===
          "applied",
      ),
      "window-control audit recorded applied close_pane outcome",
    )
    assert.ok(
      outcomes.some(
        (record) =>
          (record.outcome as { readonly code?: string } | undefined)?.code ===
          "not_on_screen",
      ),
      "window-control audit recorded not_on_screen close_pane outcome",
    )
    assert.equal(
      closes.some((record) => record.severity !== "destructive"),
      false,
      "close_pane audit records carry destructive severity",
    )

    assert.deepEqual(window.errors(), [])
  },
)
