import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gatewayHost } from "../../src/desktop-host.mjs"
import { gateway, story, waitFor } from "../../src/index.ts"

const PANEL_PLUS = ".nessa-panel [data-composer-tray-trigger]"
const PANEL_TRAY = '.nessa-panel .nessa-composer-tray[role="dialog"]'

export default story(
  {
    rule: "MENUPNL-001",
    scenario: "menu-panel-tray-pointer-focus-webkit",
    needs: ["world.local", "world.window.webkit", "world.window.host"],
    world: { gateway: gateway.local() },
  },
  async ({ world, people, abort }) => {
    const served = world.gateway
    assert.ok(served, "local gateway is running")
    const hostWindow = await people.owner.window("webkit", { host: "desktop" })
    const credential = readFileSync(served.appTokenFile, "utf8").trim()
    const panelPage = await hostWindow.page.context().newPage()
    try {
      await panelPage.setViewportSize({ width: 420, height: 760 })
      await panelPage.addInitScript(gatewayHost, {
        endpoint: served.url.replace(/^http/, "ws"),
        credential,
        panel: true,
      })
      await panelPage.goto(`${new URL(hostWindow.page.url()).origin}/index.html`, {
        waitUntil: "domcontentloaded",
        timeout: 60_000,
      })
      const plus = panelPage.locator(PANEL_PLUS)
      await waitFor(
        () => plus.count(),
        (count) => count > 0,
        abort,
        "the + button to mount",
      )

      const focused = () =>
        panelPage.evaluate((traySelector) => {
          const trayNode = document.querySelector(traySelector)
          const active = document.activeElement
          if (!trayNode || !(active instanceof HTMLElement) || !trayNode.contains(active))
            return null
          return {
            label: active.textContent?.trim() ?? "",
            outline: getComputedStyle(active).outlineStyle,
            focusVisible: active.matches(":focus-visible"),
            overflowX: getComputedStyle(trayNode).overflowX,
          }
        }, PANEL_TRAY)

      await plus.click()
      const pointer = await waitFor(
        focused,
        (state) => state !== null,
        abort,
        "tray to focus its first row",
      )
      assert.equal(
        pointer?.outline,
        "none",
        "a tray opened by pointer draws no focus ring in WebKit",
      )
      assert.equal(
        pointer?.overflowX,
        "hidden",
        "the tray never scrolls sideways in WebKit",
      )

      await panelPage.keyboard.press("ArrowDown")
      const keyboard = await waitFor(
        focused,
        (state) => state !== null && state.label !== pointer?.label,
        abort,
        "ArrowDown to move focus to the next row",
      )
      assert.notEqual(
        keyboard?.outline,
        "none",
        "keyboard focus in the tray stays visible in WebKit",
      )

      await panelPage.keyboard.press("Escape")
      await waitFor(
        () =>
          panelPage.evaluate(
            (selector) => document.querySelector(selector) === null,
            PANEL_TRAY,
          ),
        (gone) => gone,
        abort,
        "Escape to close the tray",
      )
      await plus.focus()
      await panelPage.keyboard.press("Enter")
      const opened = await waitFor(
        focused,
        (state) => state !== null,
        abort,
        "a keyboard open to focus the first row",
      )
      assert.notEqual(
        opened?.outline,
        "none",
        "a tray opened by keyboard shows its focus",
      )
    } finally {
      await panelPage.close()
    }
  },
)
