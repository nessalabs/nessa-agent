import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { appFrame } from "../lib/apps.mjs"
import { css, keys, names, selectorFor } from "../lib/selectors.mjs"
import { join } from "node:path"
import { noteLiveMountResourceAbort } from "../lib/browser.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import { withStepFailureEvidence } from "../lib/stress-step-evidence.mjs"
import { INSTANCE, expectShown, prompt, settled, titleOf } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "huddles",
  default: 1,
  what: "turns that show a voice app (the test server's talk board): its frame is allowed the microphone, it opens in the chat's panel as one tab, after Always allow its next message goes unasked, and Revoke in Settings › Access takes the trust back",
  shuffled: 630,
}

/**
 * huddle: a turn shows the test server's talk board, the host side of
 * a voice app: its frame is allowed the microphone, it opens in
 * the chat's panel as one tab however often it asks (its card a
 * row), its first message is reviewed and answered Always allow
 * this app, and its next message is sent with no review;
 * then Revoke under Settings › Access › Apps you always allow
 * takes the trust back, out of the gateway's file too
 */
export default async function huddleStep(run, step, failures) {
  const conversationId = randomUUID()
  run.failureConversationId = conversationId
  const first = prompt(run, STRESS.huddle, step)
  const page = run.page
  const shot = (what) =>
    run.evidence
      ? page
          .screenshot({ path: join(run.evidence, `huddle-${what}.png`) })
          .catch(() => {})
      : undefined
  await run.exclusive(async () => {
    // Drain background work before starting this app fixture. Otherwise its
    // three-second idle lease can expire while exclusive waits (#1327).
    await run.client.conversation.create({ conversationId, agent: run.stack.agent })
    run.checked.push(conversationId)
    await run.client.conversation.submit(
      run.client.conversation.prepare(conversationId, first),
    )
    const { view } = await settled(
      run,
      conversationId,
      new Set(),
      first,
      "completed",
      failures,
    )
    if (!view) return
    await withStepFailureEvidence(
      async () => {
        await openStressConversation(
          page,
          conversationId,
          await titleOf(run, conversationId),
        )
        await talkBoard(run, step, conversationId, failures, shot)
      },
      {
        failures,
        capture: () => shot(`${run.engine}-${step.index}-failed-before-cleanup`),
        cleanup: () => openStressConversation(page, run.main.id, run.main.title),
      },
    )
  })
}

/** The app server the scripted agent's tools come from. */
const TEST_APP_SERVER = "mcptest"

/**
 * Whether the gateway keeps `server` trusted: its
 * `<namespace>/conversations/trusted-apps.json`, `{"servers": [...]}`.
 */
function appTrusted(run, server) {
  const file = join(
    run.stack.gateway.directory,
    "ci",
    "instances",
    INSTANCE,
    "conversations",
    "trusted-apps.json",
  )
  try {
    return (JSON.parse(readFileSync(file, "utf8")).servers ?? []).includes(server)
  } catch {
    return false
  }
}

/**
 * The `huddle` step in the window: the talk board a voice app stands in
 * for. Its frame is allowed the microphone because its resource asks; it
 * opens in the chat's panel as one tab however often it asks, its card
 * becoming a row; its first message is reviewed, offering Always allow this
 * app, and once that is chosen its next message goes unasked. Trust is kept
 * gateway-wide by server; each repetition ends by revoking it from Settings,
 * so a later repetition is asked about again.
 */
async function talkBoard(run, step, conversationId, failures, shot) {
  const page = run.page
  const live = (frame) =>
    frame
      .waitForSelector('body[data-talk-state="live"]', { timeout: 20_000 })
      .then(() => true)
      .catch(() => false)
  let inline
  try {
    inline = await appFrame(page, "inline", 20_000)
  } catch {
    failures.push("the talk board's turn drew no app")
    return
  }
  if (!(await live(inline.app))) {
    failures.push("the talk board never went live inline")
    return
  }
  const allow = await (await inline.app.frameElement()).getAttribute("allow")
  if (allow !== "microphone *")
    failures.push(
      `the talk board's frame allows ${JSON.stringify(allow)}, not the microphone`,
    )
  await shot("inline")
  // In the chat's panel, one tab, and the card gives way to a row.
  const tabs = page.locator(`${css.chatPanelTabs} [title^="Close "]`)
  const tabsBefore = await tabs.count()
  const sidePanel = page.locator("#workspace-panel")
  const panelShown = async () => (await sidePanel.getAttribute("aria-hidden")) === null
  const panelWasShown = await panelShown()
  await inline.app.click('[data-talk="panel"]')
  let panel
  try {
    panel = await appFrame(page, "panel", 20_000)
  } catch {
    failures.push("the talk board's fullscreen request opened no panel tab")
    return
  }
  if (!(await live(panel.app))) {
    failures.push("the talk board never went live in the panel")
    return
  }
  const rowOnly = await waitFor(
    async () => !(await page.$(selectorFor.appFrameIn("inline"))),
    5_000,
  )
  if (!rowOnly)
    failures.push("the talk board is drawn inline while it is open in the panel")
  // Its panel mount went live and the card stayed a row, so an unsized
  // `/mcp-resources` abort from the gateway that serves it is the delivered
  // fetch (#473). Every other abort stays a failure.
  else noteLiveMountResourceAbort(run.opened, "live", run.stack.gateway.url)
  await panel.app.click('[data-talk="panel"]')
  await sleep(1_000)
  const opened = (await tabs.count()) - tabsBefore
  if (opened !== 1) failures.push(`the talk board opened ${opened} panel tabs, not one`)
  await shot("panel")
  // A message as the person: asked about once, then Always allow.
  const ask = async (text) => {
    await panel.app.fill("#text", text)
    await panel.app.click('[data-talk="send"]')
  }
  const sent = (ms) =>
    waitFor(async () => {
      const said = await panel.app.evaluate(
        () => document.getElementById("sent")?.textContent ?? "",
      )
      return said !== "" && said !== "pending" ? said : null
    }, ms)
  const firstText = `${STRESS.reply} from the talk board r${step.index} first`
  const card = page.locator(css.appApprovalCard).filter({ visible: true }).first()
  const trustedBefore = appTrusted(run, TEST_APP_SERVER)
  await ask(firstText)
  if (trustedBefore) {
    // Every repetition revokes its Always allow from Settings at its end
    // (`untrustFromSettings`), so this one should be asked again.
    failures.push(
      "the talk board was still trusted after an earlier repetition revoked it",
    )
    const firstSaid = await sent(30_000)
    if (firstSaid !== "ok")
      failures.push(
        `the already trusted talk board's first message ended ${JSON.stringify(firstSaid)}`,
      )
    if (await card.isVisible().catch(() => false))
      failures.push("the already trusted talk board's first message was reviewed")
  } else {
    const always = card.getByRole("button", { name: /always allow/i })
    const offered = await always
      .waitFor({ state: "visible", timeout: 20_000 })
      .then(() => true)
      .catch(() => false)
    if (!offered) {
      failures.push(
        "the talk board's first message was not reviewed with Always allow this app",
      )
      return
    }
    await shot("review")
    await always.click()
    const firstSaid = await sent(30_000)
    if (firstSaid !== "ok")
      failures.push(`after Always allow the talk board says ${JSON.stringify(firstSaid)}`)
    if (!(await waitFor(async () => appTrusted(run, TEST_APP_SERVER), 5_000)))
      failures.push("Always allow this app was not kept in trusted-apps.json")
  }
  await expectShown(page, `${SAYS.echo}${firstText}`, failures)
  // Its next message goes as the person, with no review.
  const secondText = `${STRESS.reply} from the talk board r${step.index} second`
  await ask(secondText)
  const secondSaid = await sent(30_000)
  if (secondSaid !== "ok")
    failures.push(`the talk board's second message ended ${JSON.stringify(secondSaid)}`)
  if (await card.isVisible().catch(() => false))
    failures.push("the talk board's second message was reviewed after Always allow")
  const reviews = (await readWithReviews(run.client, conversationId)).permissions.filter(
    (review) => review.origin?.kind === "app",
  )
  if (reviews.length)
    failures.push(`${reviews.length} app reviews are still pending after Always allow`)
  await expectShown(page, `${SAYS.echo}${secondText}`, failures)
  // Its tab closed, nothing of it is left running.
  await tabs.last().click()
  const closed = await waitFor(
    async () => !(await page.$(selectorFor.appFrameIn("panel"))),
    5_000,
  )
  if (!closed)
    failures.push("the talk board's panel frame is still drawn after its tab closed")
  // The right panel stays open with its last tab gone; leave it as found,
  // or the next step that toggles it closes it instead.
  if (!panelWasShown && (await panelShown())) {
    await page.keyboard.press("Meta+Alt+KeyB")
    if (!(await waitFor(async () => !(await panelShown()), 3_000)))
      failures.push("⌥⌘B did not close the right panel after the talk board")
  }
  // Undone from Settings: the app leaves the list and the gateway's file, so
  // the next repetition finds it asked about again.
  await untrustFromSettings(run, TEST_APP_SERVER, failures, shot)
}

/**
 * Revokes "Always allow this app" where a person does: Settings › Privacy &
 * Permissions › Access, the app's row under Apps you always allow. Leaves
 * Settings, back in the workspace.
 */
async function untrustFromSettings(run, server, failures, shot) {
  const page = run.page
  if (!(await page.$(css.settings))) await page.keyboard.press(keys.settings)
  await page.locator(css.settingsCategory, { hasText: names.privacy }).click()
  const tab = page.locator(css.settingsTab, { hasText: names.accessTab })
  if (await tab.count()) await tab.click()
  const row = page.locator(`[data-trusted-app="${server}"]`)
  const listed = await row
    .waitFor({ state: "visible", timeout: 10_000 })
    .then(() => true)
    .catch(() => false)
  if (!listed) {
    failures.push(`${server} is not listed under Apps you always allow`)
  } else {
    await shot("trusted-apps")
    await row.getByRole("button", { name: `Revoke ${server}` }).click()
    if (!(await waitFor(async () => (await row.count()) === 0, 10_000)))
      failures.push(`${server} is still listed after Revoke`)
    if (!(await waitFor(async () => !appTrusted(run, server), 5_000)))
      failures.push(`${server} is still in trusted-apps.json after Revoke`)
    const kept = await run.client.apps.trusted().catch(() => null)
    if (!kept || kept.includes(server))
      failures.push(`apps.trusted still answers ${JSON.stringify(kept)} after Revoke`)
  }
  await page.getByRole("button", { name: names.leaveSettings }).first().click()
  await page.waitForSelector(css.settings, { state: "detached", timeout: 10_000 })
}
