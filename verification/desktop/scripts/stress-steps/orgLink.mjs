import { join } from "node:path"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { startHostedGateway } from "../lib/hosted-gateway.mjs"
import { freePort } from "../lib/server.mjs"
import { composerControls, css, keys, selectorFor } from "../lib/selectors.mjs"
import { selectedStressConversation, showTasks } from "../lib/stress-conversation.mjs"
import {
  closeSettings,
  openGateways,
  prompt,
  setWindowLinking,
  settled,
} from "../lib/stress-shared.mjs"
import { openDevices } from "./gatewayPairing.mjs"
import { desktopSignIn } from "./hostedSignIn.mjs"
import { shareFromWindow } from "./resourceShareUse.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "orgLinks",
  default: 1,
  what: "the window signed in to an organization links its Mac to it from Devices › Organization after a confirm that names the organization and its key; Share… then offers the organization's people beside the Mac's own, and a chat shared with a teammate there shows them exactly one offer from the Mac, under the Mac's name; stopping the share withdraws the offer, and unlinking the Mac withdraws every offer it posted",
  after: 352,
}

const OFFER_MS = 45_000
const ORGANIZATION = "Acme Robotics"

const shot = (run, name) =>
  run.evidence
    ? run.page
        .screenshot({ path: join(run.evidence, `org-link-${run.engine}-${name}.png`) })
        .catch(() => {})
    : undefined

/** The window reads again, as focusing it does: the offer keeper runs. */
const lookAgain = (page) => page.evaluate(() => window.dispatchEvent(new Event("focus")))

export default async function orgLinkStep(run, step, failures) {
  await setWindowLinking(run, true)
  try {
    await withOrganization(run, step, failures)
  } finally {
    await setWindowLinking(run, false).catch((error) => {
      failures.push(`linking was not turned back off: ${error.message ?? error}`)
    })
  }
}

async function withOrganization(run, step, failures) {
  const hosted = await startHostedGateway(run, {
    instance: `org-link-${step.index ?? 0}`,
    native: { enabled: true, listenAddress: `127.0.0.1:${await freePort()}` },
    environment: { NESSA_ORGANIZATION_NAME: ORGANIZATION },
  })
  try {
    await orgLink(run, step, hosted, failures)
  } finally {
    await unlinkQuietly(run)
    await forgetOrganization(run, hosted)
    await hosted.close()
  }
}

/** The organization's gateway leaves Settings › Gateways, as the step found it. */
export async function forgetOrganization(run, hosted) {
  const page = run.page
  await openGateways(page).catch(() => {})
  const row = page.locator(
    `[data-gateway-url^="ws://127.0.0.1:${new URL(hosted.gateway.url).port}"]`,
  )
  const remove = row.getByRole("button", { name: "Remove" })
  if (await remove.count()) await remove.click().catch(() => {})
  await closeSettings(page).catch(() => {})
  await showTasks(page).catch(() => {})
}

export async function unlinkQuietly(run) {
  const { link } = await run.client.org.linkStatus().catch(() => ({}))
  if (link) await run.client.org.unlink().catch(() => {})
}

async function orgLink(run, step, hosted, failures) {
  const { idp } = hosted
  idp.member("user_teammate")
  const joined = await desktopSignIn(run, hosted, failures, {
    user: "user_owner",
    keep: true,
  })
  if (!joined) return
  const teammate = await hosted.signIn("user_teammate")
  const { organizationId, organizationName } = await teammate.client.org.keys()
  const teammateId = teammate.client.productSession.principalId
  const { gatewayKey } = await run.client.org.linkStatus()
  const fromMac = async () =>
    (await teammate.client.shares.offers()).offers.filter(
      (offer) => offer.gatewayKey === gatewayKey,
    )

  const page = run.page
  await openDevices(page)
  const section = page.locator(css.macOrganization)
  const link = section.locator(selectorFor.macOrganizationAction("link"))
  if (
    !(await link.waitFor({ timeout: 30_000 }).then(
      () => true,
      () => false,
    ))
  ) {
    failures.push(
      `Devices offers no link to the organization the window signed in to: ${await section.textContent().catch(() => "no Organization section")}`,
    )
    return
  }
  await shot(run, "unlinked")
  await link.click()
  const confirm = page.locator(selectorFor.macOrganizationConfirm("link"))
  await confirm.waitFor({ timeout: 10_000 })
  const dialog = page.locator(".org-link-dialog")
  const said = await dialog.textContent()
  if (!said.includes(organizationName))
    failures.push(`the link confirm does not name the organization: ${said}`)
  if (!/[0-9a-f]{4} [0-9a-f]{4} [0-9a-f]{4} [0-9a-f]{4}/.test(said))
    failures.push(`the link confirm does not show the organization's key: ${said}`)
  await shot(run, "confirm")
  await confirm.click()
  const linked = await waitFor(
    async () => (await section.getAttribute("data-mac-organization")) === "linked",
    30_000,
  )
  if (!linked) {
    failures.push(
      `the Mac did not link: ${await section.textContent().catch(() => "")} ${await dialog.textContent().catch(() => "")}`,
    )
    return
  }
  const status = await run.client.org.linkStatus()
  if (status.link?.organizationId !== organizationId)
    failures.push(`the Mac says it is linked to ${JSON.stringify(status.link)}`)
  await shot(run, "linked")

  const opening = prompt(run, STRESS.reply, step, " org-link opening")
  await showTasks(page)
  await page.keyboard.press(keys.newSession)
  const home = page.locator(`${css.focusedPane} ${css.paneHome}`)
  await home.locator(css.field).waitFor({ timeout: 15_000 })
  await home.locator(css.field).fill(opening)
  await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
  const conversationId = await waitFor(
    () => selectedStressConversation(page, opening),
    30_000,
  )
  if (!conversationId) {
    failures.push("the window's message started no chat to share")
    return
  }
  run.checked.push(conversationId)
  await settled(run, conversationId, new Set(), opening, "completed", failures)
  if (failures.length) return

  const shared = await shareFromWindow(
    run,
    page,
    conversationId,
    teammateId,
    "read",
    failures,
    `person:${organizationId}:${teammateId}`,
  )
  if (!shared) return
  const held = await run.client.shares.list({ kind: "conversation", id: conversationId })
  if (
    !held.shares.some(
      (share) =>
        share.subject.id === teammateId &&
        share.subject.organizationId === organizationId,
    )
  )
    failures.push(`the Mac holds no share for the teammate: ${JSON.stringify(held)}`)

  const one = await waitFor(async () => {
    const offers = await fromMac()
    return offers.length === 1 ? offers : null
  }, OFFER_MS)
  if (!one) {
    failures.push(
      `the teammate sees ${(await fromMac()).length} offers from the Mac after the share, not one`,
    )
    return
  }
  const name = (await run.client.devices.list()).hub?.hostname
  if (name && one[0].title !== name)
    failures.push(`the offer calls the Mac ${one[0].title}, not ${name}`)
  await lookAgain(page)
  await new Promise((resolve) => setTimeout(resolve, 2_000))
  if ((await fromMac()).length !== 1)
    failures.push("reading the Mac again posted a second offer for the same teammate")

  await run.client.shares.revoke({
    requestId: `${conversationId}-org-link-stop`,
    resource: { kind: "conversation", id: conversationId },
    subject: { kind: "person", id: teammateId, organizationId },
  })
  await lookAgain(page)
  const withdrawn = await waitFor(
    async () => ((await fromMac()).length === 0 ? true : (await lookAgain(page), false)),
    OFFER_MS,
  )
  if (!withdrawn) failures.push("stopping the share left its offer with the teammate")

  await run.client.shares.grant({
    requestId: `${conversationId}-org-link-again`,
    resource: { kind: "conversation", id: conversationId },
    subject: { kind: "person", id: teammateId, organizationId },
    access: "read",
  })
  const again = await waitFor(
    async () => ((await fromMac()).length === 1 ? true : (await lookAgain(page), false)),
    OFFER_MS,
  )
  if (!again) failures.push("sharing again did not offer the chat to the teammate again")

  await openDevices(page)
  await section.locator(selectorFor.macOrganizationAction("unlink")).click()
  await page.locator(selectorFor.macOrganizationConfirm("unlink")).click()
  const unlinked = await waitFor(
    async () => (await section.getAttribute("data-mac-organization")) === "unlinked",
    30_000,
  )
  if (!unlinked) failures.push("Unlink did not unlink the Mac")
  const cleared = await waitFor(
    async () => ((await fromMac()).length === 0 ? true : (await lookAgain(page), false)),
    OFFER_MS,
  )
  if (!cleared) failures.push("unlinking the Mac left its offers with the teammate")
  await showTasks(page)
}
