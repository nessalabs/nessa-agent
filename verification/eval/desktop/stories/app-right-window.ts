import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { story, waitFor } from "../../src/index.ts"
import { AGENT, appWorld, installedApp } from "../apps.ts"
import { refusal, settled } from "../conversations.ts"
import { WINDOW_CONTROL_AUDIT, type AuditRecord } from "../records/audit.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const SIDEBAR = "#workspace-sidebar"

export default story(
  {
    rule: "APPRIGHT-014",
    scenario: "plugin-arranges-window",
    needs: ["world.local", "world.window.chromium", "agent.mock", "records.read"],
    world: appWorld(),
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const { page } = await people.owner.window("chromium")
    const { app: opener } = await installedApp(world, owner, "opener", [
      "workspace.change",
    ])
    const { app: reader } = await installedApp(world, owner, "reader", [
      "window.get.everywhere",
    ])
    const { app: arranger, principal } = await installedApp(world, owner, "arranger", [
      "chats.change",
      "workspace.change.everywhere",
    ])
    try {
      assert.equal(await refusal(opener.window.get()), "not_allowed")
      await waitFor(
        async () => (await reader.window.get()).windows.length,
        (open) => open === 1,
        abort,
        "the plugin to see the person's one window",
      )
      const fold = { kind: "sidebar", open: false } as const
      assert.equal(await refusal(reader.window.arrange({ action: fold })), "not_allowed")

      const hidden = () =>
        page.evaluate(
          (css) => document.querySelector(css)?.getAttribute("aria-hidden") ?? null,
          SIDEBAR,
        )
      assert.notEqual(await hidden(), "true")
      await arranger.window.arrange({ action: fold })
      await waitFor(
        hidden,
        (value) => value === "true",
        abort,
        "the plugin to fold the sidebar",
      )

      const chat = randomUUID()
      const project = (await owner.plugins.list()).items.find(
        (each) => each.pluginId === "arranger",
      )?.setup?.projectId
      assert.ok(project, "setup made the plugin's own project")
      await newChat(arranger, {
        sessionId: chat,
        agent: AGENT,
        projectId: project,
      })
      await sendText(arranger, chat, "in my project")
      assert.equal(await settled(arranger, chat, "in my project", abort), "completed")
      await waitFor(
        () =>
          refusal(
            arranger.window.arrange({
              action: {
                kind: "open_session",
                sessionId: chat,
                place: "beside",
              },
            }),
          ),
        (answer) => {
          assert.ok(["allowed", "session_not_listed"].includes(answer), answer)
          return answer === "allowed"
        },
        abort,
        "the window to list the plugin's new chat and open it",
      )
      const shown = async () =>
        (await reader.window.get()).windows
          .flatMap(({ window }) => window.columns.flatMap((column) => column.panes))
          .filter((pane) => pane.item.sessionId === chat).length
      assert.equal(await shown(), 1, "the chat is on screen")
      await arranger.window.closePane({ sessionId: chat })
      assert.equal(await shown(), 0, "its pane is closed")

      const closed = (await world.records.read<AuditRecord>(WINDOW_CONTROL_AUDIT))
        .map(({ value }) => value)
        .filter((value) => value.severity === "destructive")
      assert.ok(closed.length > 0)
      for (const record of closed) {
        assert.equal(
          (record.initiator as { principalId?: string }).principalId,
          principal,
        )
        assert.equal((record.via as { kind?: string }).kind, "app")
      }
    } finally {
      opener.close()
      reader.close()
      arranger.close()
    }
  },
)
