import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import type { Page } from "playwright"
import type { DesktopHost, PersonClient } from "../../src/api.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openSettings } from "../../src/window-settings.ts"
import { activity, changedStarter } from "../apps.ts"
import { answerSetup } from "../pages/apps.ts"

const STUDENT = "student-workspace"
const LAB = "lab-notes"
const ADD_ON_PAGE = "[data-plugin-page] [data-plugin-add]"

const inSection = (trust: string, plugin: string) =>
  `[data-plugins-section="${trust}"] [data-plugin="${plugin}"]`
const openOf = (plugin: string) => `[data-plugin="${plugin}"] [data-slot="plugin-tile"]`

async function focusedOn(page: Page, selector: string, abort: AbortSignal, how: string) {
  await waitFor(
    () =>
      page.evaluate(
        (wanted) => document.activeElement?.matches(wanted) ?? false,
        selector,
      ),
    (focused) => focused,
    abort,
    `${how}: focus on ${selector}`,
  )
}

async function trustOnSheet(page: Page, appId: string): Promise<string> {
  const sheet = page.locator(`[data-setup-sheet="${appId}"]`)
  await sheet.waitFor()
  return sheet.locator("[data-setup-trust]").innerText()
}

async function installedLive(
  owner: PersonClient,
  host: DesktopHost,
  appId: string,
  digest: string,
  abort: AbortSignal,
) {
  const app = await waitFor(
    () => activity(owner, appId),
    (found) => found?.setup?.step === "live",
    abort,
    `${appId} to be set up`,
  )
  assert.equal(app?.digest, digest, `${appId} is the version that was reviewed`)
  const told = await waitFor(
    () => host.asked(),
    (seen) => seen.appConfirms.some((each) => each.appId === appId),
    abort,
    `the host to be told what was set up for ${appId}`,
  )
  assert.equal(told.appConfirms.find((each) => each.appId === appId)?.digest, digest)
  return app?.setup?.trust
}

export default story(
  {
    rule: "PLUGIN-018",
    scenario: "add-through-setup-sheet",
    needs: ["world.local", "world.window.chromium", "world.window.host", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people, abort }) => {
    const owner = await people.owner.client()
    const lab = await changedStarter(owner, LAB, "0.4.2", (manifest) => ({
      ...manifest,
      source: "labs.example.com",
    }))
    assert.ok(
      await owner.apps.approveVersion(
        LAB,
        lab.review.digest,
        { approved: true, package: lab.package },
        randomUUID(),
      ),
      "the team approves the version with its bytes",
    )
    const shipped = (await owner.apps.catalogue()).find((each) => each.appId === STUDENT)
    assert.ok(shipped, "the gateway offers Student workspace")
    const student = `catalogue:${STUDENT}:${shipped.digest}`
    const labNotes = `catalogue:${LAB}:${lab.review.digest}`

    const window = await people.owner.window("chromium", { host: "desktop" })
    const { page, host } = window
    assert.ok(host, "the window opened with its host")
    await openSettings(page, abort, "Plugins")
    await page.locator(inSection("nessa", student)).waitFor()
    await page.locator(inSection("team", labNotes)).waitFor()

    await page.locator(openOf(student)).click()
    await focusedOn(page, "#settings-heading", abort, "opening Student workspace")
    await page.locator(ADD_ON_PAGE).click()
    assert.equal(await trustOnSheet(page, STUDENT), "Made by Nessa")
    assert.equal(await answerSetup(page, abort, STUDENT, false), shipped.digest)
    await focusedOn(page, ADD_ON_PAGE, abort, "Cancel on the setup sheet")
    assert.equal(await activity(owner, STUDENT), undefined, "Cancel installs nothing")

    await page.locator(ADD_ON_PAGE).click()
    await answerSetup(page, abort, STUDENT, true)
    assert.equal(
      await installedLive(owner, host, STUDENT, shipped.digest, abort),
      "nessa",
      "it is installed as made by Nessa",
    )
    await page.locator(`[data-plugin-page="app:${STUDENT}"]`).waitFor()
    await focusedOn(page, "#settings-heading", abort, "the page of the added app")
    await page
      .getByRole("navigation", { name: "Breadcrumb" })
      .getByRole("button", { name: "Plugins", exact: true })
      .click()
    await focusedOn(page, openOf(`app:${STUDENT}`), abort, "Back from the added app")
    assert.equal(await page.locator(inSection("nessa", student)).count(), 0)

    await page.locator(openOf(labNotes)).click()
    await page.locator(ADD_ON_PAGE).click()
    assert.equal(await trustOnSheet(page, LAB), "Approved by your team")
    assert.equal(await answerSetup(page, abort, LAB, false), lab.review.digest)
    await focusedOn(page, ADD_ON_PAGE, abort, "Cancel on the setup sheet")

    await page.locator(ADD_ON_PAGE).click()
    await answerSetup(page, abort, LAB, true)
    assert.equal(
      await installedLive(owner, host, LAB, lab.review.digest, abort),
      "team",
      "it is installed as approved by the team",
    )
    await page.locator(`[data-plugin-page="app:${LAB}"]`).waitFor()
    await focusedOn(page, "#settings-heading", abort, "the page of the added app")
    await page
      .getByRole("navigation", { name: "Breadcrumb" })
      .getByRole("button", { name: "Plugins", exact: true })
      .click()
    await focusedOn(page, openOf(`app:${LAB}`), abort, "the added card")
    assert.equal(await page.locator(inSection("nessa", student)).count(), 0)
    assert.equal(
      await page.locator('[data-plugins-section="team"]').count(),
      0,
      "each added app has left what is offered",
    )
    assert.equal(await page.locator("[data-plugins-refused]").count(), 0)
    assert.deepEqual(window.errors(), [])
  },
)
