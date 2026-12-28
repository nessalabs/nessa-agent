import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const PANE_ACTIONS = 'button[aria-label="Pane Actions"]'
const BROWSER_TOOLBAR = ".workspace-browser-toolbar"
const ADDRESS_BAR = 'input[aria-label="Web address"]'

export default story(
  {
    rule: "BROWSERTAB-002",
    scenario: "browser-tab-toolbar-order-and-address-input",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page } = window

    await waitFor(
      () => page.locator("[data-workspace]").count(),
      (count) => count === 1,
      abort,
      "desktop workspace to mount",
    )

    const menu = page.locator(PANE_ACTIONS).first()
    await waitFor(
      () => menu.count(),
      (count) => count === 1,
      abort,
      "Pane Actions button to appear",
    )
    await menu.click()

    const openBrowserItem = page.getByRole("menuitem", { name: /Open Browser Tab/ })
    await waitFor(
      () => openBrowserItem.count(),
      (count) => count === 1,
      abort,
      "Open Browser Tab menu item to appear",
    )
    await openBrowserItem.click()

    const address = page.locator(ADDRESS_BAR).first()
    await waitFor(
      () => address.count(),
      (count) => count === 1,
      abort,
      "browser tab address bar to render",
    )

    const toolbar = page.locator(BROWSER_TOOLBAR).first()
    const labels = await toolbar.evaluate((el) =>
      Array.from(el.querySelectorAll("button, input")).map((node) =>
        node.getAttribute("aria-label"),
      ),
    )
    const bookmark = labels[4]
    assert.match(bookmark ?? "", /^Bookmark this page/)
    assert.deepEqual(labels, [
      "Back",
      "Forward",
      "Reload",
      "Web address",
      bookmark,
      "Downloads",
      "Private browsing",
      "More",
    ])

    assert.deepEqual(window.errors(), [])
  },
)
