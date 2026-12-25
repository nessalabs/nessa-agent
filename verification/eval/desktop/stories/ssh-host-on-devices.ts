import assert from "node:assert/strict"
import {
  advancedMode,
  closeSettings,
  gateway,
  mock,
  story,
  waitFor,
} from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SIDEBAR_VIEW_TOGGLE = ".sidebar-view-toggle"
const SIDEBAR_PLACE = ".sidebar-place"
const BOX_TILE = '[data-devices-ssh-host="box"]'
const BOX_PAGE = '[data-ssh-host-page="box"]'
const OPEN_ACTION = '[data-ssh-host-page="box"] [data-ssh-host-action="open"]'
const REMOVE_ACTION = '[data-ssh-host-page="box"] [data-ssh-host-action="remove"]'
const DEVICES_LIST = "[data-devices-list]"

const GATEWAY_ID = "gw-devices-box-eval"
const LOCAL_PORT = 48124

export default story(
  {
    rule: "REMOTEHOST-003",
    scenario: "ssh-host-shows-on-devices-opens-its-page-and-removes",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const remoteEntry = {
      remoteGatewayId: "remote-box-devices",
      sshAlias: "box",
      gatewayId: GATEWAY_ID,
      buildVersion: "0.0.3",
      localPort: LOCAL_PORT,
      addedAtSeconds: Math.floor(now() / 1000),
    }
    let registered = true

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      desktopHost: true,
      remotes: [
        { url: new RegExp(`127\\.0\\.0\\.1:${LOCAL_PORT}`), gatewayId: GATEWAY_ID },
      ],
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
        "remoteGateways.list",
        "remoteGateways.getCredential",
        "remoteGateways.remove",
      ],
      beforeGoto: async (page) => {
        await page.exposeFunction(
          "__NESSA_SSH_HOST",
          (command: string, args: Record<string, unknown>) => {
            if (command === "ssh_forwards_hold") {
              const hosts = Array.isArray(args?.hosts)
                ? (args.hosts as Array<{ gatewayId?: string }>)
                : []
              if (!registered || !hosts.some((each) => each.gatewayId === GATEWAY_ID))
                return []
              return [
                {
                  forward: 1,
                  seq: 1,
                  gatewayId: GATEWAY_ID,
                  sshAlias: "box",
                  port: LOCAL_PORT,
                  phase: "up",
                  generation: 1,
                  fails: 0,
                  detail: "",
                },
              ]
            }
            if (command === "ssh_host_run") {
              if (args?.action === "remove" && args?.alias === "box") {
                registered = false
                return { ok: true, operation: "remove", host: "box", hosts: [] }
              }
              return {
                ok: true,
                operation: String(args?.action ?? "list"),
                host: "",
                hosts: [{ alias: "box" }],
              }
            }
            return null
          },
        )
      },
      handle: (method, params) => {
        if (method === "remoteGateways.list")
          return { ok: true, payload: { items: registered ? [remoteEntry] : [] } }
        if (method === "remoteGateways.getCredential")
          return {
            ok: true,
            payload: {
              remoteGatewayId: String(params.remoteGatewayId ?? ""),
              credential: "eval-remote-credential",
            },
          }
        if (method === "remoteGateways.remove") {
          registered = false
          return { ok: true, payload: remoteEntry }
        }
        if (method === "machines.getOverview") return { ok: true, payload: {} }
        if (method === "boat.getStatus")
          return { ok: true, payload: { state: "disconnected" } }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await waitFor(
        () => page.locator("[data-workspace]").count(),
        (count) => count > 0,
        abort,
        "workspace to mount before turning on Advanced mode",
      )
      await advancedMode(page, abort)
      await closeSettings(page, abort)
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

      const tile = page.locator(BOX_TILE)
      await waitFor(
        () => tile.getAttribute("data-ssh-host-state").catch(() => null),
        (state) => state === "connected",
        abort,
        "added SSH host to show as a connected tile on Devices",
      )
      assert.match((await tile.textContent()) ?? "", /SSH host · Nessa 0\.0\.3/)

      await tile.click()
      await waitFor(
        () => page.locator(OPEN_ACTION).count(),
        (count) => count === 1,
        abort,
        "SSH host page to open with its Open action",
      )
      assert.match((await page.locator(BOX_PAGE).textContent()) ?? "", /0\.0\.3/)

      await page.locator(REMOVE_ACTION).click()
      await waitFor(
        () => page.locator(DEVICES_LIST).count(),
        (count) => count === 1,
        abort,
        "Remove to return to the device list",
      )
      await waitFor(
        () => tile.count(),
        (count) => count === 0,
        abort,
        "removed SSH host tile to leave Devices",
      )
      assert.equal(registered, false)

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
