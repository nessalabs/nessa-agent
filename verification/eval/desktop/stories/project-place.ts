import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SIDEBAR_NAV = ".workspace-sidebar nav"
const CHANNEL_SETTINGS_DIALOG = '[data-slot="dialog"]:has([data-channel-settings-tabs])'

const PROJECT_ID = "ch_placeeval2"
const PROJECT_NAME = "Place Eval Project"
const WORKING_CHAT_ID = "11111111-2222-4333-8444-555555555551"
const COORDINATOR_ID = "11111111-2222-4333-8444-555555555552"

export default story(
  {
    rule: "PROJPLACE-001",
    scenario: "project-place-confirms-working-session-before-switching-to-cloud",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const workingChat = {
      conversationId: WORKING_CHAT_ID,
      channelId: PROJECT_ID,
      title: "Working locally",
      preview: "Running on this Mac",
      createdAtMs: 1_000,
      updatedAtMs: 2_000,
      running: true,
      archived: false,
    }

    const projectChannel = {
      owner: { kind: "person", id: "owner" },
      channelId: PROJECT_ID,
      name: PROJECT_NAME,
      folder: "/tmp/place-eval-project",
      folderMade: true,
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask",
      notes: "Notes for place eval.",
      createdAtMs: 1_000,
      coordinatorConversationId: COORDINATOR_ID,
      coordinatorOn: true,
      place: {
        version: 1,
        homeBox: null as string | null,
        twins: [] as Array<{ box: string; channel: string }>,
      },
      twinOf: null,
    }

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      conversations: [workingChat],
      methods: [
        "server.health",
        "auth.session",
        "workspace.publish",
        "conversation.subscribeList",
        "conversation.unsubscribe",
        "channel.list",
        "mcpServers.list",
        "terminal.list",
        "agents.describe",
        "agents.list",
        "voice.status",
        "share.received",
        "share.candidates",
        "org.linkStatus",
        "budget.list",
        "credential.list",
        "boat.status",
      ],
      handle: (method) => {
        if (method === "channel.list") {
          return { ok: true, payload: { channels: [projectChannel], complete: true } }
        }
        if (method === "boat.status") {
          return { ok: true, payload: { state: "disconnected" } }
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before opening project Where it runs",
      )

      const projectEntry = page
        .locator(SIDEBAR_NAV)
        .getByText(PROJECT_NAME, { exact: true })
        .first()
      await waitFor(
        () => projectEntry.count(),
        (count) => count === 1,
        abort,
        "project entry to appear in sidebar",
      )
      await projectEntry.hover()

      const openSettingsBtn = page.locator(`[data-channel-settings-open="${PROJECT_ID}"]`)
      await waitFor(
        () => openSettingsBtn.count(),
        (count) => count === 1,
        abort,
        "channel settings trigger to appear on hover",
      )
      await openSettingsBtn.click()

      const sheet = page.locator(CHANNEL_SETTINGS_DIALOG)
      await waitFor(
        () => sheet.count(),
        (count) => count === 1,
        abort,
        "channel settings sheet to open",
      )

      await sheet.locator('[data-channel-settings-tab="where"]').click()
      await waitFor(
        () => sheet.locator('[data-channel-place="here"]').count(),
        (count) => count === 1,
        abort,
        "Where it runs controls to render",
      )
      assert.equal(
        await sheet.locator("[data-channel-where]").getAttribute("data-channel-where"),
        "here",
      )

      await sheet.locator('[data-channel-place="cloud"]').click()
      const confirm = page.locator("[data-place-confirm]")
      await waitFor(
        () => confirm.count(),
        (count) => count === 1,
        abort,
        "confirmation dialog to warn about the working local session",
      )
      const dialogText = (await confirm.innerText()).replace(/\s+/g, " ").trim()
      assert.match(
        dialogText,
        /Switch to your cloud box\? 1 session is working on .+, and it stays there\. New sessions will start on your cloud box\./,
      )

      await confirm.locator('[data-place-action="cancel"]').click()
      await waitFor(
        () => confirm.count(),
        (count) => count === 0,
        abort,
        "confirmation dialog to close on Cancel",
      )
      assert.equal(
        await sheet.locator("[data-channel-where]").getAttribute("data-channel-where"),
        "here",
      )

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
