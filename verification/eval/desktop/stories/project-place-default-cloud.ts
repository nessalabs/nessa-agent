import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SIDEBAR_NAV = ".workspace-sidebar nav"
const CHANNEL_SETTINGS_DIALOG = "[data-channel-settings]"

const PROJECT_ID = "ch_placeeval3"
const PROJECT_NAME = "Default Cloud Project"
const COORDINATOR_ID = "11111111-2222-4333-8444-555555555552"

export default story(
  {
    rule: "PROJPLACE-002",
    scenario: "project-place-switches-to-the-default-cloud",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const projectChannel = {
      owner: { kind: "person", id: "owner" },
      projectId: PROJECT_ID,
      name: PROJECT_NAME,
      folder: "/tmp/place-eval-project",
      folderMade: true,
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask",
      notes: "Notes for place eval.",
      createdAtMs: 1_000,
      coordinatorSessionId: COORDINATOR_ID,
      coordinatorOn: true,
      place: {
        revision: 1,
        homeBox: null as string | null,
        twins: [] as Array<{ box: string; channel: string }>,
      },
      twinOf: null,
    }

    let cloud: "disconnected" | "connected" = "disconnected"
    const boxesFor: unknown[] = []
    let boatSignIns = 0

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      conversations: [],
      methods: [
        "gateway.getHealth",
        "connection.get",
        "window.publish",
        "sessions.followList",
        "follows.stop",
        "projects.list",
        "mcpServers.list",
        "terminals.list",
        "agents.listDetails",
        "agents.list",
        "voice.getStatus",
        "shares.listReceived",
        "shares.getCandidates",
        "organization.getLink",
        "budgets.list",
        "credentials.list",
        "boat.getStatus",
        "boat.signIn",
        "agent37.getStatus",
        "boxes.getProvider",
        "boxes.ensure",
      ],
      handle: (method, params) => {
        if (method === "projects.list") {
          return { ok: true, payload: { items: [projectChannel], complete: true } }
        }
        if (method === "boat.getStatus") {
          return { ok: true, payload: { state: "disconnected" } }
        }
        if (method === "boat.signIn") {
          boatSignIns += 1
          return { ok: true, payload: { state: "disconnected" } }
        }
        if (method === "agent37.getStatus") {
          return {
            ok: true,
            payload:
              cloud === "connected"
                ? { state: cloud, template: "nessa-1" }
                : { state: cloud },
          }
        }
        if (method === "boxes.getProvider") {
          return { ok: true, payload: { cloud: "agent37" } }
        }
        if (method === "boxes.ensure") {
          boxesFor.push(params.cloud)
          return new Promise(() => {})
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
      await waitFor(
        () => sheet.innerText(),
        (text) =>
          /Agent37 isn’t connected\. Connect it in Settings › Accounts first\./.test(
            text,
          ),
        abort,
        "the switch to say that the default cloud is not connected",
      )
      assert.deepEqual(boxesFor, [])

      cloud = "connected"
      await sheet.locator('[data-place-action="retry"]').click()
      await waitFor(
        () => boxesFor.length,
        (count) => count > 0,
        abort,
        "the switch to ask for a box of the default cloud",
      )
      assert.deepEqual([...new Set(boxesFor)], ["agent37"])
      assert.equal(boatSignIns, 0)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
