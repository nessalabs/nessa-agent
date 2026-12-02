import { ASK, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css } from "../lib/selectors.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  hostNotices,
  noticeTakenBack,
  prompt,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "chatDetails",
  default: 1,
  what: "chats whose details card is opened from the header button and with ⌥⌘I: it sits under the header and 12px above the composer, Escape closes it and gives focus back, its one Decisions row says a decision waits and opens Decisions in the focus view, where the card is gone, workspace shortcuts do nothing, the chat shows beside it, and the decision is answered there",
  after: 180,
}

/**
 * chatDetails: a chat's details card, opened by its header button and by
 * ⌥⌘I, sits under the header and 12px above the composer;
 * Escape closes it and focus goes back to the button. Its one
 * Decisions row says a decision waits and opens Decisions in
 * the focus view: the card closes, ⌥⌘I does nothing there,
 * Show chat puts the chat beside it, and the decision is
 * answered there, which takes the host's notice back
 */
export default async function chatDetailsStep(run, step, failures) {
  const conversationId = randomUUID()
  run.checked.push(conversationId)
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  const naming = prompt(run, STRESS.reply, step, " details")
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, naming),
  )
  const { view: named } = await settled(
    run,
    conversationId,
    new Set(),
    naming,
    "completed",
    failures,
  )
  if (failures.length) return
  const title = await titleOf(run, conversationId)
  const asking = prompt(run, STRESS.ask, step, " details")
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, asking),
  )
  const { view: asked } = await settled(
    run,
    conversationId,
    new Set(named?.messages.map((each) => each.executionId) ?? []),
    asking,
    "completed",
    failures,
  )
  if (failures.length) return
  const rowAsk = async () => {
    const { conversations } = await run.client.conversation.list({})
    return conversations.find((each) => each.conversationId === conversationId)?.ask
  }
  const ask = await waitFor(rowAsk, 15_000)
  if (!ask) {
    failures.push("the list row does not carry the agent's ask")
    return
  }
  const notice = await waitFor(async () => {
    const notices = await hostNotices(run.page)
    return (
      notices?.up.find(
        (each) =>
          each.conversationId === conversationId &&
          each.executionId === ask.askId &&
          each.permissionId === "owner-ask",
      ) ?? null
    )
  }, 30_000)
  if (!notice) {
    failures.push("no notice was posted for the agent's ask")
    return
  }
  await openStressConversation(run.page, conversationId, title)
  const page = run.page
  const pane = page.locator(css.focusedPane)
  const button = pane.locator("[data-chat-context-button]")
  const card = page.locator("[data-chat-details-card]")
  const opened = pane.locator('[data-chat-details-card][data-state="open"]')
  const until = (locator, state = "visible") =>
    locator
      .waitFor({ state, timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
  await button.click()
  if (!(await until(opened))) {
    failures.push("Chat details did not open its card in the pane")
    return
  }
  if ((await button.getAttribute("aria-expanded")) !== "true")
    failures.push("the Chat details button does not say its card is open")
  await sleep(300)
  const place = await pane.evaluate((root) => {
    const box = (selector) => root.querySelector(selector)?.getBoundingClientRect()
    const card = box("[data-chat-details-card]")
    const header = box(".workspace-pane-header")
    const composer = box(".workspace-dock")
    if (!card || !header || !composer) return null
    return {
      card: card.toJSON(),
      header: header.toJSON(),
      composer: composer.toJSON(),
      pane: root.getBoundingClientRect().toJSON(),
    }
  })
  if (!place) failures.push("the card, header or composer could not be measured")
  else {
    if (place.card.top < place.header.bottom - 0.5)
      failures.push(
        `the card starts at ${place.card.top.toFixed(1)}, above the header's foot at ${place.header.bottom.toFixed(1)}`,
      )
    if (place.card.bottom > place.composer.top - 12 + 0.5)
      failures.push(
        `the card ends at ${place.card.bottom.toFixed(1)}, not 12px above the composer at ${place.composer.top.toFixed(1)}`,
      )
    if (
      place.card.left < place.pane.left - 0.5 ||
      place.card.right > place.pane.right + 0.5
    )
      failures.push("the card runs past its pane's sides")
  }
  const decisions = card.locator('[data-chat-context-open="decisions"]')
  if (!(await until(decisions))) {
    failures.push("the card has no Decisions row though a decision waits")
    return
  }
  if (!(await decisions.getByText("1 to decide").count()))
    failures.push("the card's Decisions row does not say one decision waits")
  await page.keyboard.press("Escape")
  if (!(await until(card, "detached"))) failures.push("Escape did not close the card")
  if (!(await button.evaluate((element) => element === document.activeElement)))
    failures.push("closing the card with Escape did not give focus back to its button")
  await page.keyboard.press("Meta+Alt+KeyI")
  if (!(await until(opened))) {
    failures.push("⌥⌘I did not open the card on the focused pane")
    return
  }
  if ((await opened.getAttribute("data-instant")) === null)
    failures.push("the card opened by ⌥⌘I animated in")
  await decisions.click()
  const view = page.locator("[data-decisions-dialog]")
  if (!(await until(view))) {
    failures.push("the Decisions row did not open Decisions in the focus view")
    return
  }
  if (!(await until(card, "detached")))
    failures.push("the card stayed open once Decisions opened")
  await page.keyboard.press("Meta+Alt+KeyI")
  await sleep(300)
  if (await card.count()) failures.push("⌥⌘I opened a card while Decisions was in front")
  const side = page.locator(`[data-chat-views-side="${conversationId}"]`)
  await view.getByRole("button", { name: "Show chat" }).click()
  if (!(await until(side)))
    failures.push("Show chat did not put the chat beside Decisions")
  else if (!(await side.getByText(asking, { exact: false }).count()))
    failures.push("the chat beside Decisions does not show the chat's own turns")
  await view.getByRole("button", { name: "Hide chat" }).first().click()
  if (!(await until(side, "detached")))
    failures.push("Hide chat did not take the chat away")
  const other = ASK.choices.findIndex((_, index) => index !== ASK.recommended)
  const label = ASK.choices[other].label
  await view.locator(`[data-decisions-pick="${other}"]`).click()
  await view.locator("[data-decisions-send]").click()
  await settled(
    run,
    conversationId,
    new Set(asked?.messages.map((each) => each.executionId) ?? []),
    label,
    "completed",
    failures,
  )
  if (
    await waitFor(async () => (await rowAsk()) === undefined, 15_000).then(
      (cleared) => !cleared,
    )
  )
    failures.push("the list row still carries the ask answered in Decisions")
  await noticeTakenBack(run, notice, "answered in the chat's Decisions", failures)
  await page.keyboard.press("Escape")
  if (!(await until(view, "detached"))) failures.push("Escape did not close Decisions")
  await openStressConversation(page, run.main.id, run.main.title)
}
