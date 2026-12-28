import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SIDEBAR_VIEW_TOGGLE = ".sidebar-view-toggle"
const SIDEBAR_PLACE = ".sidebar-place"
const DEVICES_LIST = "[data-devices-list]"
const CLOUD_TILE = "[data-devices-cloud-id]"
const BOAT_TILE = '[data-devices-cloud-id="boat"]'
const AGENT37_TILE = '[data-devices-cloud-id="agent37"]'
const ADD_DEVICE = '[data-devices-action="add"]'
const ADD_CLOUD = '[data-devices-add="cloud"]'
const CLOUD_CHOICE = "[data-devices-add-cloud]"
const BACK = '[data-devices-action="back"]'
const ADD_PAGE = '[data-devices-page="add-device"]'

export default story(
  {
    rule: "DEVICELIST-001",
    scenario: "devices-lists-only-connected-clouds-and-offers-the-rest-in-add-device",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    let boatState: "disconnected" | "connected" = "disconnected"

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
        if (method === "machines.getOverview") return { ok: true, payload: {} }
        if (method === "remoteGateways.list") return { ok: true, payload: { items: [] } }
        if (method === "boat.getStatus")
          return {
            ok: true,
            payload:
              boatState === "connected"
                ? {
                    state: "connected",
                    environment: "nessa",
                    image: "ghcr.io/nessalabs/worker:eval",
                  }
                : { state: "disconnected" },
          }
        if (method === "agent37.getStatus")
          return { ok: true, payload: { state: "connected", template: "nessa-eval" } }
        return undefined
      },
    })

    try {
      const { page } = scripted
      const toggle = page.locator(SIDEBAR_VIEW_TOGGLE).first()
      await waitFor(
        () => toggle.count(),
        (count) => count === 1,
        abort,
        "sidebar Places toggle to render",
      )
      if ((await toggle.getAttribute("data-view")) !== "places") {
        await toggle.click()
        await waitFor(
          async () =>
            (await toggle.count()) > 0 ? toggle.getAttribute("data-view") : null,
          (view) => view === "places",
          abort,
          "sidebar to switch to Places view",
        )
      }
      await page.locator(SIDEBAR_PLACE, { hasText: "Devices" }).first().click()
      await waitFor(
        () => page.locator(DEVICES_LIST).count(),
        (count) => count === 1,
        abort,
        "Devices list to render",
      )
      await waitFor(
        () =>
          page
            .locator(AGENT37_TILE)
            .getAttribute("data-devices-cloud")
            .catch(() => null),
        (state) => state === "connected",
        abort,
        "a connected Agent37 to show on Devices",
      )
      assert.equal(await page.locator(BOAT_TILE).count(), 0)
      assert.equal(await page.locator(CLOUD_TILE).count(), 1)

      await page.locator(ADD_DEVICE).click()
      await page.locator(ADD_CLOUD).click()
      await waitFor(
        async () =>
          page
            .locator(CLOUD_CHOICE)
            .evaluateAll((each) =>
              each.map((element) => element.getAttribute("data-devices-add-cloud")),
            ),
        (ids) => ids.includes("boat") && ids.includes("agent37"),
        abort,
        "Add device › Cloud to offer Boat and Agent37",
      )

      boatState = "connected"
      await page.locator(BACK).click()
      await waitFor(
        () => page.locator(ADD_PAGE).count(),
        (count) => count === 1,
        abort,
        "Back to return to Add device",
      )
      await page.locator(BACK).click()
      await waitFor(
        () => page.locator(DEVICES_LIST).count(),
        (count) => count === 1,
        abort,
        "Back to return to the device list",
      )
      await waitFor(
        () =>
          page
            .locator(BOAT_TILE)
            .getAttribute("data-devices-cloud")
            .catch(() => null),
        (state) => state === "connected",
        abort,
        "a connected Boat to show on Devices",
      )
      assert.equal(await page.locator(CLOUD_TILE).count(), 2)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
