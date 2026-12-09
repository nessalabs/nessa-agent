import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const BOX_ROW = '[data-ssh-host="box"]'
const OPEN_ACTION = '[data-ssh-host="box"] [data-ssh-host-action="open"]'
const REMOVE_ACTION = '[data-ssh-host="box"] [data-ssh-host-action="remove"]'

const GATEWAY_ID = "gw-remote-box-eval"
const LOCAL_PORT = 48123

type ForwardWire = {
  forward: string
  seq: number
  gatewayId: string
  sshAlias: string
  port: number
  phase: "starting" | "connected" | "reconnecting" | "stopped"
  generation: number
  fails: number
  detail: string
}

export default story(
  {
    rule: "REMOTEHOST-001",
    scenario: "remote-ssh-host-connects-recovers-and-removes-in-gateways-settings",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const remoteEntry = {
      id: "remote-box-1",
      sshAlias: "box",
      gatewayId: GATEWAY_ID,
      buildVersion: "0.0.3",
      localPort: LOCAL_PORT,
      addedAt: Math.floor(now() / 1000),
    }

    let registered = true
    let seq = 1
    let currentView: ForwardWire | null = {
      forward: "fwd-box",
      seq,
      gatewayId: GATEWAY_ID,
      sshAlias: "box",
      port: LOCAL_PORT,
      phase: "connected",
      generation: 1,
      fails: 0,
      detail: "",
    }

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      desktopHost: true,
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
        "remote.list",
        "remote.remove",
      ],
      beforeGoto: async (page) => {
        await page.exposeFunction(
          "__NESSA_SSH_HOST",
          (command: string, args: Record<string, unknown>) => {
            if (command === "ssh_forwards_hold") {
              const hosts = Array.isArray(args?.hosts)
                ? (args.hosts as Array<{ gatewayId?: string }>)
                : []
              const held = hosts.find((each) => each.gatewayId === GATEWAY_ID)
              if (!held) {
                currentView = null
                return []
              }
              return currentView ? [currentView] : []
            }
            if (command === "ssh_host_run") {
              if (args?.action === "list") {
                return {
                  ok: true,
                  operation: "list",
                  host: "",
                  hosts: registered ? [{ alias: "box" }] : [],
                }
              }
              if (args?.action === "remove" && args?.alias === "box") {
                registered = false
                currentView = null
                return { ok: true, operation: "remove", host: "box", hosts: [] }
              }
              return {
                ok: true,
                operation: String(args?.action ?? ""),
                host: "",
                hosts: [],
              }
            }
            return null
          },
        )
      },
      handle: (method) => {
        if (method === "remote.list") {
          const items = registered ? [remoteEntry] : []
          assert.equal(
            JSON.stringify(items).includes("credential"),
            false,
            "remote.list must never expose stored credentials",
          )
          return { ok: true, payload: { items } }
        }
        if (method === "remote.remove") {
          registered = false
          return { ok: true, payload: remoteEntry }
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
      await page.keyboard.press("ControlOrMeta+,")
      await waitFor(
        () => page.locator(SETTINGS).isVisible(),
        (visible) => visible,
        abort,
        "Settings dialog to open",
      )
      await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).click()
      await page.locator(SETTINGS_TAB, { hasText: "Gateways" }).click()

      const box = page.locator(BOX_ROW)
      const openBtn = page.locator(OPEN_ACTION)
      await waitFor(
        () => openBtn.count(),
        (count) => count === 1,
        abort,
        "SSH host row to show connected with Open in browser action",
      )
      assert.match((await box.textContent()) ?? "", /Connected/)

      const emitForward = async (wire: ForwardWire) => {
        currentView = wire
        await page.evaluate((payload) => {
          ;(
            window as unknown as {
              __fakeHostEmit?: (event: string, data: unknown) => number
            }
          ).__fakeHostEmit?.("ssh-forward-changed", payload)
        }, wire)
      }

      seq += 1
      await emitForward({
        forward: "fwd-box",
        seq,
        gatewayId: GATEWAY_ID,
        sshAlias: "box",
        port: LOCAL_PORT,
        phase: "reconnecting",
        generation: 1,
        fails: 1,
        detail: "ssh master exited",
      })
      await waitFor(
        () => openBtn.count(),
        (count) => count === 0,
        abort,
        "SSH host row to leave connected state when master drops",
      )

      seq += 1
      await emitForward({
        forward: "fwd-box",
        seq,
        gatewayId: GATEWAY_ID,
        sshAlias: "box",
        port: LOCAL_PORT,
        phase: "connected",
        generation: 2,
        fails: 0,
        detail: "",
      })
      await waitFor(
        () => openBtn.count(),
        (count) => count === 1,
        abort,
        "SSH host row to reconnect on the same port with incremented generation",
      )
      assert.equal(currentView?.generation, 2)
      assert.equal(currentView?.port, LOCAL_PORT)

      await page.locator(REMOVE_ACTION).click()
      await waitFor(
        () => box.count(),
        (count) => count === 0,
        abort,
        "SSH host row to detach after Remove",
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
