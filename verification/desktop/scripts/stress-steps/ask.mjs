import {
  ASK,
  SAYS,
  STRESS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { selectorFor } from "../lib/selectors.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  expectShown,
  hostNotices,
  measureDecisions,
  noticeTakenBack,
  prompt,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "asks",
  default: 1,
  what: "times an agent asks its owner one decision in a conversation the window does not show: the row waits on the person, the host's notice says the question without the window moving, and the tapped choice is sent as the person's message, which takes the card and the notice away",
  after: 80,
}

/**
 * ask: an agent asks its owner one decision (`ask_owner`) in a
 * conversation the window does not show: the list row carries
 * it, the row waits on the person, and the host's notice says
 * the question and names the conversation, all without the
 * window leaving the conversation it shows. Opening the
 * notice brings up its card, with each choice and the one
 * recommended; tapping the other choice sends its label as
 * the person's message, which the agent answers, and the
 * card, the row's ask and the notice all go
 */
export default async function askStep(run, step, failures) {
  const conversationId = randomUUID()
  run.checked.push(conversationId)
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  // Named by a first turn, so the notice has a title to say.
  const naming = prompt(run, STRESS.reply, step, " ask")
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
  const shown = await run.page
    .locator(`${selectorFor.sessionListRowFor(run.main.id)}[aria-selected=true]`)
    .count()
  const asking = prompt(run, STRESS.ask, step)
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
  if (
    ask.question !== ASK.question ||
    ask.choices.map((each) => each.label).join("|") !==
      ASK.choices.map((each) => each.label).join("|") ||
    ask.recommended !== ASK.recommended ||
    ask.reason !== ASK.reason
  )
    failures.push(`the row's ask is ${JSON.stringify(ask)}, not what the agent asked`)
  // The row waits on the person, though the window does not follow it.
  const waiting = await run.page
    .locator(
      `.workspace-list [data-list-group="needs-you"] [data-session-row="${conversationId}"]`,
    )
    .waitFor({ timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
  if (!waiting) failures.push("the asked conversation's row does not wait on the person")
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
  if (notice.title !== ASK.question)
    failures.push(
      `the ask's notice says ${JSON.stringify(notice.title)}, not the question`,
    )
  if (notice.body !== title)
    failures.push(
      `the ask's notice names ${JSON.stringify(notice.body)}, not the conversation ${JSON.stringify(title)}`,
    )
  // Nothing was taken from the person: the window shows what it showed.
  const still = await run.page
    .locator(`${selectorFor.sessionListRowFor(run.main.id)}[aria-selected=true]`)
    .count()
  if (still !== shown)
    failures.push("the window left the conversation it showed when the agent asked")
  const listening = await run.page.evaluate(
    (id) => window.__fakeHostOpenNotice?.(id) ?? 0,
    conversationId,
  )
  if (listening !== 1)
    failures.push(`${listening} windows listened for an opened notice, not 1`)
  const card = run.page.locator(`[data-owner-ask="${ask.askId}"]`)
  const drawn = await card
    .waitFor({ timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
  if (!drawn) {
    failures.push("opening the ask's notice did not bring up its card")
    return
  }
  // The chat only says a decision waits: the question and what the agent
  // suggests. Deciding happens in Decisions, which Decide opens on it.
  const suggestion = ASK.choices[ASK.recommended].label
  if (!(await card.getByText(ASK.question).count()))
    failures.push("the chat's decision pointer does not say the question")
  if (!(await card.getByText(`suggests ${suggestion}`, { exact: false }).count()))
    failures.push("the chat's decision pointer does not say what the agent suggests")
  await card.locator("[data-owner-ask-decide]").click()
  const view = run.page.locator(`[data-decisions-view]`)
  const decide = view.locator(`[data-decisions-decide="${ask.askId}"]`)
  const opened = await decide
    .waitFor({ timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
  if (!opened) {
    failures.push("Decide did not open Decisions on the chat's decision")
    return
  }
  // Measured, not seen: the side column keeps one left edge, and Decide
  // stays inside the window at the run's size and at a small one.
  await measureDecisions(run.page, ask.askId, "at the run's size", failures)
  const size = run.page.viewportSize()
  if (size) {
    await run.page.setViewportSize({ width: 720, height: 560 })
    await sleep(300)
    await measureDecisions(run.page, ask.askId, "at 720×560", failures)
    await run.page.setViewportSize(size)
    await sleep(300)
  }
  const marked = decide.locator(
    `[data-decisions-choice="${suggestion}"] [data-decisions-suggested]`,
  )
  if (
    (await decide.locator("[data-decisions-suggested]").count()) !== 1 ||
    !(await marked.count())
  )
    failures.push("Decisions does not mark the one suggested choice")
  for (const choice of ASK.choices)
    if (!(await decide.getByText(choice.consequence).count()))
      failures.push(`Needs you does not say what ${JSON.stringify(choice.label)} does`)
  // The person picks the other choice; nothing goes until Decide.
  const other = ASK.choices.find((_, index) => index !== ASK.recommended).label
  await decide.locator(`[data-decisions-choice="${other}"]`).click()
  await sleep(300)
  if ((await rowAsk())?.askId !== ask.askId)
    failures.push("picking a choice in Decisions answered before Decide")
  await decide.locator("[data-decisions-send]").click()
  await settled(
    run,
    conversationId,
    new Set(asked?.messages.map((each) => each.executionId) ?? []),
    other,
    "completed",
    failures,
  )
  await expectShown(run.page, `${SAYS.answered}${other}`, failures)
  const gone = await card
    .waitFor({ state: "detached", timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
  if (!gone) failures.push("the ask's card stayed after the person answered")
  // Decisions moves past what was answered: nothing of it is offered again.
  const offeredAgain = await view
    .locator(`[data-decisions-decide="${ask.askId}"]`)
    .waitFor({ state: "detached", timeout: 15_000 })
    .then(() => false)
    .catch(() => true)
  if (offeredAgain)
    failures.push("Decisions still offers the decision the person answered")
  await run.page.keyboard.press("Escape")
  await view.waitFor({ state: "detached", timeout: 15_000 }).catch(() => {
    failures.push("Escape did not close Decisions")
  })
  if (
    await waitFor(async () => (await rowAsk()) === undefined, 15_000).then(
      (cleared) => !cleared,
    )
  )
    failures.push("the list row still carries the ask the person answered")
  await noticeTakenBack(run, notice, "answered with a choice", failures)
  await openStressConversation(run.page, run.main.id, run.main.title)
}
