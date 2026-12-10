import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const SIDEBAR_VIEW_TOGGLE = ".sidebar-view-toggle"
const SIDEBAR_PLACE = ".sidebar-place"
const DEVICES_ADD_ACTION = '[data-devices-action="add"]'
const DEVICES_GATEWAY_TILE = '[data-devices-add="gateway"]'
const GATEWAY_PAIRING_PAGE = '[data-devices-page="add-gateway"]'
const GATEWAY_PAIRING_CODE = "[data-gateway-code]"
const GATEWAY_PAIRING_CHOICE = "[data-gateway-choice]"
const GATEWAY_PAIRING_INVITATION = "[data-gateway-invitation]"

export default story(
  {
    rule: "GWPAIR-001",
    scenario: "gateway-pairing-invitation-lifecycle-and-resume",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: {
      gateway: gateway.local({ native: true }),
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    assert.ok(world.gateway, "local gateway is running")
    const ownerToken = readFileSync(world.gateway.ownerTokenFile, "utf8").trim()
    const client = await people.owner.app()
    const ownerClient = await people.owner.client()
    const opened = await people.owner.window("chromium", { host: "desktop" })
    const { page } = opened

    const enterAddGateway = async () => {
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
      const devicesRow = page.locator(SIDEBAR_PLACE, { hasText: "Devices" }).first()
      await waitFor(
        () => devicesRow.count(),
        (count) => count === 1,
        abort,
        "Devices row to render",
      )
      await devicesRow.click()
      const addButton = page.locator(DEVICES_ADD_ACTION).first()
      await waitFor(
        () => addButton.count(),
        (count) => count === 1,
        abort,
        "Add device button to render",
      )
      await addButton.click()
      await waitFor(
        () => page.locator(DEVICES_GATEWAY_TILE).count(),
        (count) => count === 1,
        abort,
        "Add gateway tile to render",
      )
      await page.locator(DEVICES_GATEWAY_TILE).click()
      await waitFor(
        () => page.locator(GATEWAY_PAIRING_PAGE).count(),
        (count) => count === 1,
        abort,
        "Add gateway pairing page to open",
      )
    }

    await enterAddGateway()
    assert.equal(
      (await client.pairing.pending()).items.length,
      0,
      "opening Add gateway must not create an invitation",
    )

    await page.getByRole("button", { name: "Continue", exact: true }).click()
    const createBtn = page.getByRole("button", {
      name: "Create invitation",
      exact: true,
    })
    await waitFor(
      () => createBtn.count(),
      (count) => count === 1,
      abort,
      "Create invitation button to appear",
    )
    await createBtn.click()
    await waitFor(
      () => page.locator(GATEWAY_PAIRING_CODE).count(),
      (count) => count === 1,
      abort,
      "one-use pairing code to render",
    )
    const choiceText = (await page.locator(GATEWAY_PAIRING_CHOICE).textContent()) ?? ""
    assert.ok(
      choiceText.includes("no person link"),
      `default invitation must show no person link, got: ${choiceText}`,
    )

    await page.getByRole("button", { name: "Cancel invitation", exact: true }).click()
    await waitFor(
      async () => (await client.pairing.pending()).items.length,
      (count) => count === 0,
      abort,
      "cancelling invitation to clear pending list",
    )

    await page.getByRole("button", { name: "Back", exact: true }).click()
    await waitFor(
      () => page.locator(DEVICES_ADD_ACTION).count(),
      (count) => count === 1,
      abort,
      "Back button to return to Devices list",
    )
    await page.locator(DEVICES_ADD_ACTION).first().click()
    await waitFor(
      () => page.locator(DEVICES_GATEWAY_TILE).count(),
      (count) => count === 1,
      abort,
      "Add gateway tile to render again",
    )
    await page.locator(DEVICES_GATEWAY_TILE).click()
    await waitFor(
      () => page.locator(GATEWAY_PAIRING_PAGE).count(),
      (count) => count === 1,
      abort,
      "Add gateway page to reopen for same-person invitation",
    )
    await page.getByRole("checkbox", { name: "Both gateways belong to me" }).check()
    await page.getByLabel("Owner access token").fill(ownerToken)
    await page.getByRole("button", { name: "Continue", exact: true }).click()
    await waitFor(
      () => createBtn.count(),
      (count) => count === 1,
      abort,
      "Create invitation button after owner sign-in",
    )
    await createBtn.click()
    await waitFor(
      () => page.locator(GATEWAY_PAIRING_CODE).count(),
      (count) => count === 1,
      abort,
      "same-person invitation code to render",
    )

    const invitationHex = await page
      .locator(GATEWAY_PAIRING_INVITATION)
      .getAttribute("data-gateway-invitation")
    assert.ok(invitationHex, "invitation element carries hex id")
    const invitationId = Array.from(Buffer.from(invitationHex, "hex"))
    const status = await ownerClient.pairing.status(invitationId)
    assert.equal(status.samePerson, true, "canonical samePerson=true stored on gateway")
    assert.equal(
      await page.getByRole("checkbox", { includeHidden: true }).count(),
      0,
      "same-person choice is immutable once invitation is created",
    )

    const secretLeaked = await page.evaluate(
      (secret) =>
        [
          ...Object.values(localStorage),
          ...Object.values(sessionStorage),
          location.href,
        ].some((value) => value.includes(secret)),
      ownerToken,
    )
    assert.equal(secretLeaked, false, "owner credential must not persist in storage/URL")

    await page.reload()
    await enterAddGateway()
    await page
      .getByRole("button", { name: "Resume owner invitations", exact: true })
      .click()
    await page.getByLabel("Owner access token").fill(ownerToken)
    await page.getByRole("button", { name: "Continue", exact: true }).click()
    const resumeBtn = page.getByRole("button", {
      name: new RegExp(`Resume ${invitationHex}`),
    })
    await waitFor(
      () => resumeBtn.count(),
      (count) => count === 1,
      abort,
      "resumable invitation row to appear after reload",
    )
    await resumeBtn.click()
    await waitFor(
      () => page.locator(GATEWAY_PAIRING_CHOICE).count(),
      (count) => count === 1,
      abort,
      "resumed invitation details to render",
    )
    const resumedChoice = (await page.locator(GATEWAY_PAIRING_CHOICE).textContent()) ?? ""
    assert.ok(
      resumedChoice.includes("same person"),
      `resumed invitation kept same person choice, got: ${resumedChoice}`,
    )
    assert.equal(
      await page.locator(GATEWAY_PAIRING_CODE).count(),
      0,
      "reload must not reconstruct the one-use code",
    )

    await ownerClient.pairing.cancel(invitationId)
    assert.deepEqual(opened.errors(), [])
  },
)
