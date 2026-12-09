import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const SETTINGS = ".settings"
const SETTINGS_CATEGORY = ".settings-nav-item"
const SETTINGS_TAB = '.settings-tabs [role="tab"]'
const LINKED = "[data-linked]"
const PAIRING_DIALOG = '[data-slot="dialog"]:has([data-linked-pairing])'
const SIGNAL_ORB = '[data-slot="signal-orb"]'
const QR_ORB = '[data-slot="qr-orb"]'
const FINGERPRINT = '[data-slot="key-fingerprint"]'

const INVITATION_ID = Array.from({ length: 16 }, (_, i) => i + 1)
const DEVICE_KEY = Array.from({ length: 32 }, (_, i) => (i + 7) % 256)

function linkedAction(name: string): string {
  return `[data-linked-action="${name}"]`
}

export default story(
  {
    rule: "LINKING-001",
    scenario: "linking-pairing-modal-claim-and-approve",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const baseWindow = await people.owner.window("chromium", { host: "desktop" })
    const now = () => world.clock.wallNow()

    const devices: Record<string, unknown>[] = [
      {
        id: "owner-credential",
        principalId: "owner",
        organizationId: "personal",
        audienceId: "gateway",
        issuedAt: 1_700_000_000,
        expiresAt: null,
        revokedAt: null,
        grants: [
          {
            action: "conversation.read",
            resource: { organizationId: "personal", id: "gateway" },
          },
          {
            action: "credential.manage",
            resource: { organizationId: "personal", id: "gateway" },
          },
        ],
      },
    ]

    const state: {
      invitation: Record<string, unknown> | null
      approved: boolean
    } = {
      invitation: null,
      approved: false,
    }

    const scripted = await openScriptedGatewayPage(baseWindow.page, {
      now,
      handle: (method) => {
        if (method === "credential.list") {
          return { ok: true, payload: { credentials: devices } }
        }
        if (method === "pairing.tunnel") {
          return {
            ok: true,
            payload: {
              enabled: false,
              mode: "quick",
              hasToken: false,
              ingress: "127.0.0.1:47651",
              status: "off",
            },
          }
        }
        if (method === "pairing.pending") {
          return {
            ok: true,
            payload: {
              complete: true,
              items: state.invitation ? [state.invitation] : [],
            },
          }
        }
        if (method === "pairing.create") {
          state.invitation = {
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
          return { ok: true, payload: { code: "WXYZ-6789", status: state.invitation } }
        }
        if (method === "pairing.approve") {
          state.approved = true
          state.invitation = null
          devices.push({
            id: "paired-phone-credential",
            principalId: "owner",
            organizationId: "personal",
            audienceId: "gateway",
            issuedAt: Math.floor(now() / 1000),
            expiresAt: null,
            revokedAt: null,
            grants: [
              {
                action: "conversation.read",
                resource: { organizationId: "personal", id: "gateway" },
              },
            ],
          })
          return {
            ok: true,
            payload: {
              status: {
                invitationId: INVITATION_ID,
                consentId: Array.from({ length: 16 }, () => 2),
                generation: 2,
                class: "gateway-owner-conversation-read-write",
                grant: {
                  action: "conversation.read",
                  resource: { organizationId: "personal", id: "gateway" },
                },
                createdAtMs: 1_000,
                expiresAtMs: now() + 120_000,
                phase: "approved",
                cleanupPending: false,
              },
            },
          }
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
        (phase) => phase === "on",
        abort,
        "Linked devices tab to load in on state",
      )

      await page.locator(linkedAction("pair")).click()
      const dialog = page.locator(PAIRING_DIALOG)
      await waitFor(
        () => dialog.locator('[data-slot="pairing-code-value"]').count(),
        (count) => count === 1,
        abort,
        "pairing modal to render code",
      )

      const insideSettings = await dialog.evaluate((node) =>
        Boolean(node.closest("[data-settings-layers]")),
      )
      assert.equal(
        insideSettings,
        true,
        "pairing modal must render inside Settings layers",
      )
      assert.equal(await dialog.locator(SIGNAL_ORB).count(), 1)
      assert.equal(await page.locator(QR_ORB).count(), 0)
      const code = (
        await dialog.locator('[data-slot="pairing-code-value"]').innerText()
      ).replace(/\s+/g, "")
      assert.equal(code, "WXYZ-6789")

      await page.keyboard.press("Escape")
      await waitFor(
        () => dialog.count(),
        (count) => count === 0,
        abort,
        "Escape to close pairing modal",
      )
      await page.locator(linkedAction("show")).click()
      await waitFor(
        () => dialog.locator('[data-slot="pairing-code-value"]').count(),
        (count) => count === 1,
        abort,
        "Show code to reopen pairing modal",
      )
      const reopenedCode = (
        await dialog.locator('[data-slot="pairing-code-value"]').innerText()
      ).replace(/\s+/g, "")
      assert.equal(reopenedCode, code)

      assert.ok(
        state.invitation !== null,
        "pairing.create must have populated invitation",
      )
      state.invitation = {
        ...state.invitation,
        generation: 2,
        phase: "claimed",
        claimedDeviceKey: DEVICE_KEY,
      }

      const approveBtn = dialog.locator(linkedAction("approve"))
      await waitFor(
        () => approveBtn.count(),
        (count) => count === 1,
        abort,
        "Approve button to appear after phone claims code",
      )
      assert.equal(await approveBtn.isDisabled(), false)
      assert.ok((await dialog.locator(FINGERPRINT).count()) >= 1)

      await approveBtn.click()
      await waitFor(
        () => state.approved,
        (done) => done,
        abort,
        "pairing.approve RPC to be sent",
      )
      await waitFor(
        () => page.locator("[data-credential]").count(),
        (count) => count === 1,
        abort,
        "approved phone credential to appear in linked devices list",
      )

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
