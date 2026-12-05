import { css, names } from "../lib/selectors.mjs"
import {
  openPlace,
  openStressConversation,
  showTasks,
} from "../lib/stress-conversation.mjs"
import {
  closeSettings,
  openLinkedDevices,
  switchLinking,
  windowRead,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "gatewayPairings",
  default: 1,
  what: "times Devices › Add device › Gateway makes a PeerRead invitation with each choice (no person link, then the same person after an explicit Human sign-in), keeps the choice read-only once made and cancels it, before the conversation goes on",
  shuffled: 390,
}

export default async function gatewayPairingStep(run, step, failures) {
  // A gateway invitation needs the native listener, off in this run until
  // a person turns it on in Settings › Linked devices; it goes off again
  // once both choices are cancelled.
  const linked = await run.exclusive(async () => {
    await openLinkedDevices(run.page)
    const on = await switchLinking(run, true, failures)
    if (on) await closeSettings(run.page)
    return on
  })
  if (!linked) return
  const page = run.page
  await openDevices(page)
  await page.locator(css.devicesAddAction).click()
  const kinds = await page
    .locator("[data-devices-add]")
    .evaluateAll((each) => each.map((button) => button.getAttribute("data-devices-add")))
  if (
    JSON.stringify(kinds) !==
    JSON.stringify(["gateway", "organization", "phone", "cloud"])
  )
    failures.push(`Add device offers ${JSON.stringify(kinds)}`)
  await page.locator(css.devicesBackAction).click()
  for (const samePerson of [false, true]) {
    await page.locator(css.devicesAddAction).click()
    await page.locator(css.devicesGatewayTile).click()
    if (samePerson) {
      await page.getByRole("checkbox", { name: "Both gateways belong to me" }).check()
      await page.getByLabel("Owner access token").fill(run.stack.token())
    }
    await page.getByRole("button", { name: "Continue", exact: true }).click()
    await page.getByRole("button", { name: "Create invitation", exact: true }).click()
    await page.locator(css.gatewayPairingCode).waitFor({ timeout: 15_000 })
    const choice = await page.locator(css.gatewayPairingChoice).innerText()
    if (!choice.includes(samePerson ? "same person" : "no person link"))
      failures.push("gateway invitation lost its saved choice")
    if (await page.getByRole("checkbox").count())
      failures.push("gateway invitation choice remained editable after creation")
    await page.getByRole("button", { name: "Cancel invitation", exact: true }).click()
    await page
      .getByRole("button", { name: "End pairing sign-in" })
      .waitFor({ state: "hidden" })
    await page.getByRole("button", { name: "Back", exact: true }).click()
  }
  // Linking goes off first: the gateway starts again, and the window's
  // changes after it (Settings closed) are said on the new connection.
  await run.exclusive(async () => {
    await openLinkedDevices(page)
    if (await switchLinking(run, false, failures)) await closeSettings(page)
  })
  if (await page.$(css.settings)) await closeSettings(page)
  await showTasks(page)
  await openStressConversation(page, run.main.id, run.main.title)
  // The restarted gateway holds the window again: an agent reads it.
  await windowRead(
    run,
    run.main.id,
    step,
    " after pairing",
    failures,
    (said) => said.windows?.length === 1,
  )
}

/** Opens Settings › Connections › Linked devices, as a person does. */
/**
 * Devices, the sidebar's place for the hub's machines and Add device, as a
 * person reaches it: Settings closed, nessa's mark, then the Devices row.
 */
export async function openDevices(page) {
  if (await page.$(css.settings)) await closeSettings(page)
  await openPlace(page, names.devicesPlace)
  await page.locator(css.devicesAddAction).waitFor({ timeout: 15_000 })
}
