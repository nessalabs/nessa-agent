import assert from "node:assert/strict"
import { gateway, mock, openSettings, story, waitFor } from "../../src/index.ts"

const DEVICES_BACK = '[data-devices-action="back"]'
const DEVICES_ADD_ACTION = '[data-devices-action="add"]'
const DEVICES_ADD_TILE = "[data-devices-add]"
const DEVICES_GATEWAY_TILE = '[data-devices-add="gateway"]'
const GATEWAY_PAIRING_PAGE = '[data-devices-page="add-gateway"]'

export default story(
  {
    rule: "GWPAIR-001",
    scenario: "devices-add-gateway-tiles-and-choice",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const windowHandle = await people.owner.window("chromium", { host: "desktop" })
    const { page } = windowHandle

    await openSettings(page, abort, "Devices")
    const addButton = page.locator(DEVICES_ADD_ACTION).first()
    await waitFor(
      () => addButton.count(),
      (count) => count === 1,
      abort,
      "Devices Add device button to render",
    )
    await addButton.click()

    await waitFor(
      () => page.locator(DEVICES_ADD_TILE).count(),
      (count) => count === 4,
      abort,
      "Add device view to list four device tiles",
    )
    const kinds = await page
      .locator(DEVICES_ADD_TILE)
      .evaluateAll((buttons) => buttons.map((b) => b.getAttribute("data-devices-add")))
    assert.deepEqual(kinds, ["gateway", "phone", "ssh", "server"])

    await page.locator(DEVICES_GATEWAY_TILE).click()
    await waitFor(
      () => page.locator(GATEWAY_PAIRING_PAGE).count(),
      (count) => count === 1,
      abort,
      "Add gateway pairing page to open",
    )

    const samePersonCheckbox = page.getByRole("checkbox", {
      name: "Both gateways belong to me",
    })
    await waitFor(
      () => samePersonCheckbox.count(),
      (count) => count === 1,
      abort,
      "same-person gateway checkbox to render",
    )
    assert.equal(await samePersonCheckbox.isChecked(), false)
    await samePersonCheckbox.check()
    assert.equal(await samePersonCheckbox.isChecked(), true)
    await samePersonCheckbox.uncheck()
    assert.equal(await samePersonCheckbox.isChecked(), false)

    await page.locator(DEVICES_BACK).click()
    await waitFor(
      () => page.locator(DEVICES_ADD_ACTION).count(),
      (count) => count === 1,
      abort,
      "Back button to return to Devices list",
    )

    assert.deepEqual(windowHandle.errors(), [])
  },
)
