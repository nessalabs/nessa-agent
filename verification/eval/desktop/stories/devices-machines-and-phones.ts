import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const GB = 1024 ** 3
const STUDIO = {
  hostname: "Studio",
  os: "macos",
  osVersion: "26.1",
  arch: "aarch64",
  cpus: 16,
  cpuPermille: 240,
  memoryTotalBytes: 64 * GB,
  memoryUsedBytes: 21 * GB,
  diskTotalBytes: 1024 * GB,
  diskUsedBytes: 312 * GB,
}

export default story(
  {
    rule: "DEVICELIST-001",
    scenario: "devices-holds-machines-and-phones-only",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now: () => world.clock.wallNow(),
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
        "machines.getOverview",
        "boat.getStatus",
        "agent37.getStatus",
        "remoteGateways.list",
      ],
      handle: (method) => {
        if (method === "machines.getOverview")
          return { ok: true, payload: { hub: STUDIO } }
        if (method === "remoteGateways.list") return { ok: true, payload: { items: [] } }
        if (method === "boat.getStatus")
          return {
            ok: true,
            payload: {
              state: "connected",
              environment: "nessa",
              image: "ghcr.io/nessalabs/worker:eval",
            },
          }
        if (method === "agent37.getStatus")
          return { ok: true, payload: { state: "connected", template: "nessa-eval" } }
        return undefined
      },
    })

    try {
      const { page } = scripted
      const toggle = page.locator(".sidebar-view-toggle").first()
      await toggle.waitFor()
      if ((await toggle.getAttribute("data-view")) !== "places") await toggle.click()
      await page.locator(".sidebar-place", { hasText: "Devices" }).first().click()

      const machines = page.locator('[data-devices-page="machines"] [data-machine]')
      const stats = async () =>
        (await machines.count()) === 1
          ? machines
              .locator("[data-machine-stat]")
              .evaluateAll((each) => each.map((stat) => stat.textContent))
          : []
      const shown = await waitFor(
        stats,
        (each) => each.length === 3,
        abort,
        "this Mac to show how busy it is",
      )
      assert.deepEqual(shown, ["CPU24%", "Memory21 GB of 64 GB", "Disk312 GB of 1 TB"])

      await page.locator('[data-devices-action="manage"]').click()
      const list = page.locator('#settings-panel [data-devices-page="list"]')
      await list.locator("[data-devices-hub]").waitFor()
      assert.match(
        (await list.locator("[data-devices-hub]").textContent()) ?? "",
        /Studio/,
      )
      assert.doesNotMatch((await list.textContent()) ?? "", /Boat|Agent37|AWS|[Tt]eam/)

      await page.locator('[data-devices-action="add"]').click()
      const kinds = page.locator("[data-devices-add]")
      await kinds.first().waitFor()
      const offered = await kinds.evaluateAll((each) =>
        each.map((tile) => tile.getAttribute("data-devices-add")),
      )
      assert.ok(offered.includes("phone"))
      assert.ok(!offered.includes("organization") && !offered.includes("cloud"))

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
