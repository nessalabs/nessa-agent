import { css, names } from "./selectors.mjs"
import { openPlace } from "./stress-conversation.mjs"

export const awsSetupFixture = "verification/eval/desktop/fixtures/aws-setup/index.html"

export const awsSetupStates = {
  cloud: { state: "profiles", stop: "add-cloud" },
  listed: { state: "working", stop: "list" },
  profiles: { page: "profiles" },
  "many-profiles": { page: "profiles" },
  looking: { page: "looking" },
  foreign: { page: "foreign" },
  create: {
    page: "create",
    fill: { "gateway-address": "team.example.com", "admin-email": "sam@example.com" },
  },
  company: { page: "create" },
  refused: { page: "create" },
  confirm: { page: "create", confirm: true },
  working: { page: "working" },
  verifying: { page: "working", point: true },
  stopped: { page: "working" },
  ready: { page: "ready", address: true },
  update: { page: "update", address: true },
  "review-update": { page: "review" },
  undone: { page: "undone", part: "network" },
  removable: { page: "removable" },
  "not-serving": { page: "not-serving", point: true },
}

export const awsSetupPage = (name) =>
  `${awsSetupFixture}?state=${awsSetupStates[name].state ?? name}`

export async function openAwsSetup(page, name) {
  const state = awsSetupStates[name]
  await openPlace(page, names.devicesPlace)
  if (state.stop === "list") {
    await page.locator("[data-devices-aws]").waitFor()
    return
  }
  await page.locator(css.devicesAddAction).click()
  await page.locator('[data-devices-add="cloud"]').click()
  const tile = page.locator('[data-devices-add-cloud="aws"]')
  await tile.waitFor()
  if (state.stop === "add-cloud") return
  await tile.click()
  const sheet = page.locator(
    `[data-devices-page="add-aws"][data-aws-page="${state.page}"]`,
  )
  await sheet.waitFor()
  if (state.page === "profiles")
    await page.locator("[data-aws-profile]").first().waitFor()
  for (const [field, value] of Object.entries(state.fill ?? {}))
    await page.locator(`[data-aws-field="${field}"]`).fill(value)
  if (state.page === "create") await sheet.locator("[data-aws-total]").waitFor()
  if (state.confirm) {
    await page.locator("[data-aws-confirm]").waitFor()
    return
  }
  if (state.part) await sheet.locator(`[data-aws-work-row="${state.part}"]`).click()
  if (state.address) await sheet.getByText("team.example.com").first().waitFor()
  if (state.point) await sheet.getByText("203.0.113.10").first().waitFor()
  await sheet.evaluate((node) => {
    document.activeElement?.blur()
    for (let each = node; each; each = each.parentElement) each.scrollTop = 0
  })
  await page.waitForFunction(
    () => getComputedStyle(document.querySelector(".aws-page")).opacity === "1",
  )
}
