import { join } from "node:path"
import { createHash, randomUUID } from "node:crypto"
import { tinyPng } from "../../../../scripts/conversation-smoke/tiny-png.mjs"
import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import { startHostedGateway } from "../lib/hosted-gateway.mjs"
import { freePort } from "../lib/server.mjs"
import { composerControls, css } from "../lib/selectors.mjs"
import { showTasks } from "../lib/stress-conversation.mjs"
import { prompt, setWindowLinking } from "../lib/stress-shared.mjs"
import { linkTo, startGateway, startRelay } from "./guestShare.mjs"
import { desktopSignIn } from "./hostedSignIn.mjs"
import { forgetOrganization, unlinkQuietly } from "./orgLink.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "teammateReaches",
  default: 1,
  what: "the window of a teammate signed in to an organization, its Mac linked there, lists under Shared with you a chat a colleague shared with them on the colleague's own gateway, named by that gateway; it opens in the window's own chat view over the bridge through the teammate's Mac, shows the colleague's turn and its picture, read over the bridge, and takes the teammate's comment, which the colleague's gateway keeps; with the colleague's gateway gone the chat and its row say it is away and come back once it is, and once the colleague's gateway leaves the organization the row goes",
  after: 353,
}

const ORGANIZATION = "Acme Robotics"
const OWNER_MAC = "Saurav's Mac"
const REACH_MS = 90_000

const shot = (run, name) =>
  run.evidence
    ? run.page
        .screenshot({
          path: join(run.evidence, `teammate-reach-${run.engine}-${name}.png`),
        })
        .catch(() => {})
    : undefined

/** The window reads again, as focusing it does: offers and shares are read. */
const lookAgain = (page) => page.evaluate(() => window.dispatchEvent(new Event("focus")))

export default async function teammateReachStep(run, step, failures) {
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
  const relayAddress = `127.0.0.1:${await freePort()}`
  const hosted = await startHostedGateway(run, {
    instance: `teammate-reach-${step.index ?? 0}`,
    native: { enabled: true, listenAddress: `127.0.0.1:${await freePort()}` },
    environment: { NESSA_ORGANIZATION_NAME: ORGANIZATION },
  })
  const started = []
  try {
    await teammateReach(run, step, hosted, relayAddress, started, failures)
  } finally {
    await unlinkQuietly(run)
    await forgetOrganization(run, hosted)
    for (const each of started.reverse()) await each.close().catch(() => {})
    await hosted.close()
  }
}

async function teammateReach(run, step, hosted, relayAddress, started, failures) {
  const page = run.page
  hosted.idp.member("user_owner")
  const joined = await desktopSignIn(run, hosted, failures, {
    user: "user_teammate",
    keep: true,
  })
  if (!joined) return
  const owner = await hosted.signIn("user_owner")
  started.push({ close: async () => owner.client.close() })
  const keys = await owner.client.org.keys()
  started.push(await startRelay(run, keys, relayAddress))
  const teammate = await hosted.signIn("user_teammate")
  started.push({ close: async () => teammate.client.close() })
  const teammateId = teammate.client.productSession.principalId
  await linkTo(
    { client: run.client },
    { client: teammate.client, principalId: teammateId },
    keys,
    relayAddress,
  )

  const personal = await startGateway(run, `teammate-reach-personal-${step.index ?? 0}`)
  started.push(personal)
  const ownerId = owner.client.productSession.principalId
  await linkTo(
    personal,
    { client: owner.client, principalId: ownerId },
    keys,
    relayAddress,
  )
  const { gatewayKey } = await personal.client.org.gatewayProof({
    organizationId: keys.organizationId,
    person: ownerId,
  })

  const chatId = randomUUID()
  const said = prompt(run, STRESS.reply, step, " teammate-reach hello")
  await personal.client.conversation.create({
    conversationId: chatId,
    agent: run.stack.agent,
  })
  const image = await holdImage(personal.client, chatId)
  await personal.client.conversation.submit(
    personal.client.conversation.prepare(chatId, said, [image]),
  )
  const answered = await waitFor(async () => {
    const view = await personal.client.conversation.read(chatId)
    return view.messages?.length ? view : null
  }, 60_000)
  if (!answered) failures.push("the colleague's own chat never answered")
  const subject = { kind: "person", id: teammateId, organizationId: keys.organizationId }
  const resource = { kind: "conversation", id: chatId }
  const requestId = (what) => `tr${step.index}-${what}-s${run.knobs.seed}`
  await personal.client.shares.grant({
    requestId: requestId("comment"),
    resource,
    subject,
    access: "comment",
  })
  await owner.client.shares.offer({
    requestId: requestId("offer"),
    gatewayKey,
    subject: { kind: "person", id: teammateId },
    title: OWNER_MAC,
  })

  const entry = page.locator(".shared-with-you-entry")
  const list = page.locator("[data-shared-with-you]")
  const row = page.locator(
    `[data-shared-gateway][data-shared-row="conversation:${chatId}"]`,
  )
  const showList = async () => {
    await lookAgain(page)
    if (!(await list.isVisible()) && (await entry.count()))
      await entry.click().catch(() => {})
  }
  await showTasks(page)
  const listed = await waitFor(async () => {
    await showList()
    return (await row.count()) > 0
  }, REACH_MS)
  if (!listed) {
    await shot(run, "no-list")
    failures.push(
      `Shared with you does not list the chat shared from the colleague's own gateway: ${await list
        .textContent()
        .catch(() => "no Shared with you")}`,
    )
    return
  }
  const detail = await row.textContent()
  if (!detail.includes(OWNER_MAC) || !detail.includes("Can comment"))
    failures.push(`the reached chat's row says ${detail}`)
  await shot(run, "list")

  const chat = page.locator(
    `${css.focusedPane} .workspace-conversation[data-viewer="comment"]`,
  )
  await row.click()
  const opened = await waitFor(
    async () => (await chat.count()) > 0 && (await chat.textContent()).includes(said),
    30_000,
  )
  if (!opened) {
    failures.push(
      `the reached chat does not open with the colleague's turn: ${await page
        .locator(css.focusedPane)
        .textContent()
        .catch(() => "no pane")}`,
    )
    return
  }
  const picture = chat
    .locator('.workspace-message[data-role="user"]')
    .filter({ hasText: said })
    .locator('ul[aria-label="1 attachment"] img')
  const painted = await waitFor(
    async () =>
      (await picture.count()) === 1 &&
      (await picture.evaluate((img) => img.complete && img.naturalWidth > 0)),
    30_000,
  )
  if (!painted)
    failures.push("the image in the colleague's turn is not read back over the bridge")
  await shot(run, "chat")

  const remark = prompt(run, "teammate remark", step)
  await chat.locator(css.field).fill(remark)
  await chat.getByRole(...composerControls.send).click({ timeout: 10_000 })
  const kept = await waitFor(async () => {
    const view = await personal.client.conversation.read(chatId)
    return view.notes?.find((note) => note.text === remark)
  }, 30_000)
  if (!kept)
    failures.push("the teammate's comment is not kept on the colleague's gateway")

  const away = chat.locator("[data-shared-away]")
  personal.client.close()
  await personal.gateway.restart("SIGTERM", async () => {
    const shownAway = await waitFor(async () => (await away.count()) > 0, 60_000)
    if (!shownAway) {
      failures.push(
        `with the colleague's gateway gone the chat says ${await chat
          .locator(".workspace-dock")
          .textContent()
          .catch(() => "nothing")}, not away`,
      )
      return
    }
    const words = await away.textContent()
    if (!words.includes(`${OWNER_MAC} is away`))
      failures.push(`the away note says ${words}`)
    await shot(run, "away")
  })
  personal.client = await connectClient(personal.gateway, personal.instance)
  const back = await waitFor(
    async () => (await away.count()) === 0 && (await chat.locator(css.field).count()) > 0,
    REACH_MS,
  )
  if (!back)
    failures.push("the chat still says away once the colleague's gateway is back")

  await personal.client.org.unlink()
  const gone = await waitFor(async () => {
    await showList()
    return (await row.count()) === 0
  }, REACH_MS)
  if (!gone)
    failures.push(
      "Shared with you still lists the chat after the colleague's gateway left the organization",
    )
  await showTasks(page)
}

/** The colleague's chat holds a picture, as their own window would upload it. */
async function holdImage(client, conversationId) {
  const { asImageAttachment } = await import("@nessa/client")
  const file = {
    digest: `sha256:${createHash("sha256").update(tinyPng).digest("hex")}`,
    mimeType: "image/png",
    size: tinyPng.length,
  }
  const began = await client.attachments.begin(conversationId, file)
  const stored =
    began.state === "stored"
      ? began.stored
      : await client.attachments.upload(began.ticket, {
          mimeType: "image/png",
          bytes: new Blob([tinyPng], { type: "image/png" }),
        })
  const image = asImageAttachment(stored)
  if (!image)
    throw new Error(`the colleague's gateway holds the image as ${stored.mimeType}`)
  return image
}
