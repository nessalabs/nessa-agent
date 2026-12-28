import assert from "node:assert/strict"
import {
  closeSettings,
  gateway,
  mock,
  openSettings,
  story,
  waitFor,
} from "../../src/index.ts"
import { openScriptedGatewayPage } from "../pages/scripted-gateway.ts"

const ORGANIZATION = "https://acme.example.test"
const ISSUER = "https://idp.example.test"
const SIDEBAR_VIEW_TOGGLE = ".sidebar-view-toggle"
const SIDEBAR_PLACE = ".sidebar-place"
const ADD_DEVICE = '[data-devices-action="add"]'
const ADD_ORGANIZATION = '[data-devices-add="organization"]'
const CARD = '[data-devices-page="add-organization"]'
const ART = ".organization-card-art svg"
const FIELD = "[data-organization-address]"
const CHECK = '[data-organization-action="check"]'
const SIGN_IN = '[data-organization-action="sign-in"]'
const BACK = '[data-organization-action="back"]'
const NOTICE = "[data-organization-message]"
const DEVICES_BACK = '[data-devices-action="back"]'

export default story(
  {
    rule: "ORGCARD-002",
    scenario: "back-keeps-the-link",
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
        "organization.getMembershipSource",
        "groups.list",
      ],
      handle: (method) => {
        if (method === "organization.getMembershipSource")
          return { ok: true, payload: { managed: false } }
        if (method === "machines.getOverview") return { ok: true, payload: {} }
        if (method === "remoteGateways.list") return { ok: true, payload: { items: [] } }
        if (method === "boat.getStatus")
          return { ok: true, payload: { state: "disconnected" } }
        if (method === "agent37.getStatus")
          return { ok: true, payload: { state: "disconnected" } }
        return undefined
      },
    })

    try {
      const { page } = scripted
      const cors = { "access-control-allow-origin": "*" }
      await page.route(`${ORGANIZATION}/.well-known/nessa-identity`, (route) =>
        route.fulfill({
          status: 200,
          headers: cors,
          contentType: "application/json",
          body: JSON.stringify({
            issuer: ISSUER,
            clientId: "nessa-desktop",
            audience: "nessa-desktop",
            scopes: ["openid"],
          }),
        }),
      )
      const heading = page.locator(`${CARD} .organization-card-title`)
      const step = () => page.locator(CARD).getAttribute("data-organization-step")
      const type = async (text: string) => {
        await page.locator(FIELD).fill(text)
      }

      await page.locator("[data-workspace-switcher]").click()
      await page.locator('[data-workspace-action="join-organization"]').click()
      const dialog = page.getByRole("dialog", { name: "Join an organization" })
      await dialog.waitFor({ timeout: 15_000 })
      await dialog.locator(ART).waitFor()
      assert.equal(
        await dialog.locator(".organization-card-title").textContent(),
        "Join an organization",
      )
      assert.equal(await dialog.locator(BACK).count(), 0, "the first step has no back")
      assert.equal(await dialog.locator(CHECK).isDisabled(), true, "Join waits for text")
      await dialog.locator(FIELD).fill(`${ORGANIZATION}/invite/abc123`)
      await dialog.locator(CHECK).click()
      await dialog.locator(SIGN_IN).waitFor()
      await waitFor(
        () =>
          page.evaluate(
            () =>
              document.activeElement?.getAttribute("data-organization-action") ?? null,
          ),
        (focused) => focused === "sign-in",
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "focus to land on the organization's sign-in inside the dialog",
      )
      await page.keyboard.press("Escape")
      await dialog.waitFor({ state: "detached" })

      await openSettings(page, abort, "People")
      await page.locator("[data-join-organization]").click()
      await dialog.locator(FIELD).waitFor()
      assert.equal(
        await dialog.evaluate((panel) => {
          const settings = document.querySelector<HTMLElement>(".settings")
          if (!settings) return "settings closed"
          settings.style.pointerEvents = "auto"
          const { x, y, width, height } = panel.getBoundingClientRect()
          const front = document.elementFromPoint(x + width / 2, y + height / 2)
          settings.style.pointerEvents = ""
          return panel.contains(front) ? "in front" : "behind settings"
        }),
        "in front",
        "Join an organization opens in front of Settings",
      )
      await page.keyboard.press("Escape")
      await dialog.waitFor({ state: "detached" })
      assert.equal(await page.locator(".settings").count(), 1, "Settings stays open")
      await waitFor(
        () =>
          page.evaluate(
            () => document.activeElement?.hasAttribute("data-join-organization") ?? false,
          ),
        (back) => back,
        AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
        "focus to return to Join an organization",
      )
      await closeSettings(page, abort)

      const toggle = page.locator(SIDEBAR_VIEW_TOGGLE).first()
      await waitFor(
        () => toggle.count(),
        (count) => count === 1,
        abort,
        "sidebar toggle",
      )
      if ((await toggle.getAttribute("data-view")) !== "places") await toggle.click()
      await page.locator(SIDEBAR_PLACE, { hasText: "Devices" }).first().click()
      await page.locator(ADD_DEVICE).click()
      await page.locator(ADD_ORGANIZATION).click()
      await page.locator(CARD).locator(ART).waitFor()
      assert.equal(await page.locator(BACK).count(), 0)

      await type("not an address")
      await page.locator(CHECK).click()
      assert.equal(
        await page.locator(NOTICE).textContent(),
        "That isn’t an invite link or an organization’s address.",
      )
      await type(`${ORGANIZATION}/invite/abc123`)
      assert.equal(await page.locator(NOTICE).count(), 0, "typing clears the notice")

      await page.locator(CHECK).click()
      await waitFor(
        step,
        (shown) => shown === "ready",
        abort,
        "the organization's sign-in",
      )
      assert.equal(await heading.textContent(), "Join acme.example.test")
      assert.equal(
        await page.locator(SIGN_IN).textContent(),
        "Sign in with idp.example.test",
      )

      assert.equal(await page.locator(DEVICES_BACK).count(), 0, "one back at a time")
      await page.locator(BACK).click()
      await waitFor(step, (shown) => shown === "address", abort, "back to the field")
      assert.equal(await page.locator(DEVICES_BACK).count(), 1)
      assert.equal(
        await page.locator(FIELD).inputValue(),
        `${ORGANIZATION}/invite/abc123`,
      )
      assert.equal(await page.locator(BACK).count(), 0)

      await page.locator(CHECK).click()
      await waitFor(step, (shown) => shown === "ready", abort, "the sign-in once more")

      assert.deepEqual(scripted.pageErrors, [])
      assert.deepEqual(scripted.consoleErrors, [])
    } finally {
      await scripted.close()
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
