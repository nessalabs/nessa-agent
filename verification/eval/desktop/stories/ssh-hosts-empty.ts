import assert from "node:assert/strict"
import {
  advancedMode,
  gateway,
  mock,
  openSettings,
  story,
  waitFor,
} from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

export default story(
  {
    rule: "REMOTEHOST-002",
    scenario: "ssh-hosts-empty-state-shows-config-note",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      desktopHost: true,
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
        "remoteGateways.list",
      ],
      beforeGoto: async (page) => {
        await page.exposeFunction(
          "__NESSA_SSH_HOST",
          (command: string, args: Record<string, unknown>) => {
            if (command === "ssh_forwards_hold") return []
            if (command === "ssh_host_run") {
              return {
                ok: true,
                operation: String(args?.action ?? "list"),
                host: "",
                hosts: [],
              }
            }
            return null
          },
        )
      },
      handle: (method) => {
        if (method === "remoteGateways.list") {
          return { ok: true, payload: { items: [] } }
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
        "workspace to mount before opening Gateways settings",
      )
      await advancedMode(page, abort)
      await openSettings(page, abort, "Gateways")

      await waitFor(
        () => page.getByText("No hosts in your ~/.ssh/config").count(),
        (count) => count === 1,
        abort,
        "empty SSH hosts note to render",
      )
      assert.equal(await page.locator("[data-ssh-host]").count(), 0)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
