import assert from "node:assert/strict"
import type { Page } from "playwright"
import productProtocol from "../../../../protocol/product/v1.json" with { type: "json" }
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const SETTINGS_PANEL = "#settings-panel"
const LINKED = "[data-linked]"
const LINKING_SWITCH = "[data-linking-switch] [role='switch']"
const TUNNEL = "[data-tunnel]"
const TUNNEL_MORE = "[data-tunnel-more]"
const TUNNEL_SWITCH = "[data-tunnel] [role='switch']"
const TUNNEL_ADDRESS = "[data-tunnel-address]"
const PAIRING_DIALOG = '[data-slot="dialog"]:has([data-linked-pairing])'
const SIGNAL_ORB = '[data-slot="signal-orb"]'
const QR_ORB = '[data-slot="qr-orb"]'

const WIRE_CODES = [
  "pairing_not_configured",
  "pairing_not_found",
  "pairing_busy",
  "pairing_unavailable",
  "pairing_slot_occupied",
  "pairing_linking_off",
  "forbidden",
  "unauthorized",
  "invalid_request",
]

const NESSA_RELAY = productProtocol["x-nessaRelay"]
const INVITATION_ID = Array.from({ length: 16 }, (_, i) => i + 1)

function linkedAction(name: string): string {
  return `[data-linked-action="${name}"]`
}

async function openLinkedDevicesTab(page: Page, abort: AbortSignal): Promise<void> {
  await waitFor(
    () => page.locator("[data-workspace]").count(),
    (count) => count > 0,
    abort,
    "workspace to mount before opening Linked devices",
  )
  await page.keyboard.press("ControlOrMeta+,")
  await waitFor(
    () => page.locator(SETTINGS).isVisible(),
    (visible) => visible,
    abort,
    "Settings dialog to open",
  )
  await page.locator(SETTINGS_CATEGORY, { hasText: "Connections" }).click()
  await page.locator(SETTINGS_TAB, { hasText: "Linked devices" }).click()
  await waitFor(
    async () => {
      const root = page.locator(LINKED)
      if ((await root.count()) === 0) return null
      return root.getAttribute("data-linked")
    },
    (phase) => phase !== null && phase !== "checking",
    abort,
    "Linked devices phase to settle",
  )
}

function assertNoWireCodes(text: string): void {
  const leaked = WIRE_CODES.filter((code) => text.includes(code))
  assert.deepEqual(leaked, [], `raw wire codes leaked into Linked devices UI: ${leaked}`)
}

export default story(
  {
    rule: "LINKED-001",
    scenario: "linked-devices-pair-turns-linking-on-tunnel-refused-and-revoke",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const makeCredential = (id: string, actions: string[]) => ({
      id,
      principalId: "owner",
      organizationId: "personal",
      audienceId: "gateway",
      issuedAt: 1_700_000_000,
      expiresAt: null,
      revokedAt: null,
      grants: actions.map((action) => ({
        action,
        resource: { organizationId: "personal", id: "gateway" },
      })),
    })

    const scenario = {
      mode: "off" as "off" | "on" | "refused",
      tunnelEnabled: false,
      tunnelMode: "quick",
      invitations: [] as Record<string, unknown>[],
      devices: [
        makeCredential("owner-credential", ["conversation.read", "credential.manage"]),
        makeCredential("phone-credential", ["conversation.read"]),
      ],
    }

    const restartTimers = new Set<ReturnType<typeof setTimeout>>()
    const scheduleRestart = (socket: import("playwright").WebSocketRoute) => {
      const handle = setTimeout(() => {
        restartTimers.delete(handle)
        try {
          void Promise.resolve(
            socket.close({
              code: 1012,
              reason: JSON.stringify({ code: "gateway_restarting", retryable: true }),
            }),
          ).catch(() => {})
        } catch {
          return
        }
      }, 50)
      restartTimers.add(handle)
    }

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      handle: (method, params, socket) => {
        if (method === "credential.list") {
          return { ok: true, payload: { credentials: scenario.devices } }
        }
        if (method === "credential.revoke") {
          scenario.devices = scenario.devices.filter(
            (item) => item.id !== params.credentialId,
          )
          return {
            ok: true,
            payload: { credentialId: params.credentialId, revision: 1 },
          }
        }
        if (!method.startsWith("pairing.")) {
          return undefined
        }
        if (method === "pairing.setLinking") {
          scenario.mode = params.enabled ? "on" : "off"
          scheduleRestart(socket)
          return {
            ok: true,
            payload: { enabled: params.enabled, applies: "restarting" },
          }
        }
        if (scenario.mode === "off") {
          return {
            ok: false,
            error: { code: "pairing_not_configured", message: "off" },
          }
        }
        if (scenario.mode === "refused") {
          return { ok: false, error: { code: "forbidden", message: "no" } }
        }
        if (method === "pairing.setTunnel") {
          scenario.tunnelEnabled = params.enabled === true
          scenario.tunnelMode = String(params.mode ?? scenario.tunnelMode)
          scheduleRestart(socket)
          return {
            ok: true,
            payload: {
              enabled: scenario.tunnelEnabled,
              mode: scenario.tunnelMode,
              applies: "restarting",
            },
          }
        }
        if (method === "pairing.tunnel") {
          return {
            ok: true,
            payload: {
              enabled: scenario.tunnelEnabled,
              mode: scenario.tunnelMode,
              hasToken: false,
              ingress: "127.0.0.1:47651",
              status: scenario.tunnelEnabled ? "ready" : "off",
              ...(scenario.tunnelEnabled
                ? { address: "https://linked-check.trycloudflare.com" }
                : {}),
              relay: NESSA_RELAY,
            },
          }
        }
        if (method === "pairing.pending") {
          return { ok: true, payload: { complete: true, items: scenario.invitations } }
        }
        if (method === "pairing.create") {
          const created = {
            invitationId: INVITATION_ID,
            consentId: Array.from({ length: 16 }, () => 2),
            generation: 1,
            class: "gateway-owner-conversation-read-write",
            grant: {
              action: "conversation.read",
              resource: { organizationId: "personal", id: "gateway" },
            },
            createdAtMs: 1_000,
            expiresAtMs: now() + 120_000,
            phase: "available",
            cleanupPending: false,
          }
          scenario.invitations.push(created)
          return { ok: true, payload: { code: "ABCD-2345", status: created } }
        }
        if (method === "pairing.cancel") {
          scenario.invitations.length = 0
          return {
            ok: true,
            payload: {
              invitationId: INVITATION_ID,
              consentId: Array.from({ length: 16 }, () => 2),
              generation: 1,
              class: "gateway-owner-conversation-read-write",
              grant: {
                action: "conversation.read",
                resource: { organizationId: "personal", id: "gateway" },
              },
              createdAtMs: 1_000,
              expiresAtMs: now() + 120_000,
              phase: "terminal",
              cleanupPending: false,
              terminal: {
                cause: "cancelled",
                initiator: { kind: "principal", principalId: "owner" },
              },
            },
          }
        }
        return undefined
      },
    })

    try {
      const { page } = scripted
      await openLinkedDevicesTab(page, abort)

      assert.equal(await page.locator(LINKED).getAttribute("data-linked"), "off")
      await waitFor(
        () =>
          page.evaluate(async () => {
            await document.fonts.ready
            const list = document.querySelector<HTMLElement>(".settings-tabs")
            const tab = list?.querySelector<HTMLElement>('[aria-selected="true"]')
            if (!list || !tab) return null
            const style = getComputedStyle(list)
            return (
              style.getPropertyValue("--settings-tab-x") === `${tab.offsetLeft}px` &&
              style.getPropertyValue("--settings-tab-w") === `${tab.offsetWidth}px`
            )
          }),
        (placed) => placed === true,
        abort,
        "the selected tab's pill to sit exactly under Linked devices once fonts load",
      )
      assert.equal(await page.locator(LINKING_SWITCH).count(), 0)
      assert.equal(await page.locator(linkedAction("pair")).count(), 1)
      assertNoWireCodes(await page.locator(SETTINGS_PANEL).innerText())

      await page.locator(linkedAction("pair")).click()
      const dialog = page.locator(PAIRING_DIALOG)
      await waitFor(
        () => dialog.locator('[data-slot="pairing-code-value"]').count(),
        (count) => count === 1,
        abort,
        "Pair to turn linking on, restart the gateway, and show a code",
      )
      assert.equal(await page.locator(LINKED).getAttribute("data-linked"), "on")
      const shownCode = (
        await dialog.locator('[data-slot="pairing-code-value"]').innerText()
      ).replace(/\s+/g, "")
      assert.equal(shownCode, "ABCD2345")
      assert.equal(await dialog.locator(SIGNAL_ORB).count(), 1)
      assert.equal(await page.locator(QR_ORB).count(), 0)

      await page.keyboard.press("Escape")
      await waitFor(
        () => dialog.count(),
        (count) => count === 0,
        abort,
        "pairing modal to close on Escape",
      )
      await waitFor(
        () => page.locator(linkedAction("show")).count(),
        (count) => count === 1,
        abort,
        "Show code action to remain after Escape",
      )
      await page.locator(linkedAction("show")).click()
      await waitFor(
        () => dialog.locator(linkedAction("cancel")).count(),
        (count) => count === 1,
        abort,
        "pairing modal to reopen via Show code",
      )
      await dialog.locator(linkedAction("cancel")).click()
      await waitFor(
        () => page.locator(linkedAction("pair")).count(),
        (count) => count === 1,
        abort,
        "Pair action to return after cancelling invitation",
      )

      assert.equal(await page.locator(TUNNEL).count(), 0)
      assert.equal(await page.locator(LINKING_SWITCH).count(), 0)
      await page.locator(TUNNEL_MORE).click()
      await waitFor(
        async () => {
          const group = page.locator(TUNNEL)
          if ((await group.count()) === 0) return null
          return group.getAttribute("data-tunnel-enabled")
        },
        (enabled) => enabled === "false",
        abort,
        "Web tunnel group to load in off state",
      )
      assert.equal(
        await page.locator(LINKING_SWITCH).getAttribute("aria-checked"),
        "true",
      )
      await page.locator(TUNNEL_SWITCH).click()
      await waitFor(
        () => page.locator(TUNNEL_ADDRESS).count(),
        (count) => count === 1,
        abort,
        "Web tunnel address to appear after restart",
      )
      assert.equal(
        await page.locator(TUNNEL_ADDRESS).innerText(),
        "https://linked-check.trycloudflare.com",
      )

      const creds = page.locator("[data-credential]")
      assert.equal(await creds.count(), 1)
      await page.locator(linkedAction("revoke")).click()
      await waitFor(
        () => page.locator(linkedAction("confirm-revoke")).count(),
        (count) => count === 1,
        abort,
        "Confirm revoke button to appear",
      )
      await page.locator(linkedAction("confirm-revoke")).click()
      await waitFor(
        () => creds.count(),
        (count) => count === 0,
        abort,
        "revoked device to disappear from list",
      )
      assertNoWireCodes(await page.locator(SETTINGS_PANEL).innerText())
      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(
        scripted.consoleErrors.filter((line) => !line.includes("WebSocket")),
        [],
      )
    } finally {
      for (const timer of restartTimers) clearTimeout(timer)
      restartTimers.clear()
      await scripted.close()
    }

    const refusedScripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      handle: (method) => {
        if (method.startsWith("pairing."))
          return { ok: false, error: { code: "forbidden", message: "no" } }
        return undefined
      },
    })
    try {
      const { page } = refusedScripted
      await openLinkedDevicesTab(page, abort)
      assert.equal(await page.locator(LINKED).getAttribute("data-linked"), "refused")
      const refusedText = await page.locator(SETTINGS_PANEL).innerText()
      assert.ok(refusedText.includes("auth recover-owner"))
      assert.equal(await page.locator(linkedAction("pair")).count(), 0)
      assertNoWireCodes(refusedText)
      assert.deepEqual(refusedScripted.pageErrors, [])
      assert.deepEqual(refusedScripted.consoleErrors, [])
    } finally {
      await refusedScripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
