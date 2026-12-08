import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { QUESTION } from "../../../../scripts/mcp-test-server/scenarios/stress/turns.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { setTimeout as sleep } from "node:timers/promises"
import { waitFor } from "../lib/gateway-stack.mjs"
import { measureDecisions, prompt, settled, titleOf } from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "questions",
  default: 1,
  what: "times an agent asks a native two-field question: the chat shows one card that says it asks 2 questions, Answer opens Needs you on the first page, each page is decided alone and nothing goes before the last, one answer then carries both picks, and the list row stops listing it; an agent whose binding takes no questions fails the turn instead",
  after: 300,
}

/**
 * An agent's own native question: the chat shows it as one card that says
 * how many things it asks, Answer opens Needs you on its first page, each
 * page is decided on its own and nothing goes until the last, then one
 * answer carries every pick and the list row stops listing the question.
 * An agent whose binding takes no questions is never offered them.
 */
export default async function questionStep(run, step, failures) {
  const conversationId = randomUUID()
  run.checked.push(conversationId)
  await run.client.conversation.create({ conversationId, agent: run.stack.agent })
  const naming = prompt(run, STRESS.reply, step, " question")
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
  const seen = new Set(named?.messages.map((each) => each.executionId) ?? [])
  const asking = prompt(run, STRESS.question, step)
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, asking),
  )
  if (run.stack.agent !== "claude") {
    await settled(run, conversationId, seen, asking, "failed", failures)
    return
  }
  const until = (locator, state = "visible") =>
    locator
      .waitFor({ state, timeout: 15_000 })
      .then(() => true)
      .catch(() => false)
  const rowQuestions = async () => {
    const { conversations } = await run.client.conversation.list({})
    return conversations.find((each) => each.conversationId === conversationId)?.questions
  }
  const listed = await waitFor(async () => (await rowQuestions())?.length, 30_000)
  if (!listed) {
    failures.push("the list row does not list the agent's question")
    return
  }
  const { page } = run
  await openStressConversation(page, conversationId, await titleOf(run, conversationId))
  const card = page.locator(".decision-pointer[data-question]")
  if (!(await until(card))) {
    failures.push("the chat does not show the agent's question as a card")
    return
  }
  const said = (await card.innerText()).replace(/\s+/g, " ")
  if (!said.includes(`is asking you ${QUESTION.fields.length} questions`))
    failures.push(`the question card reads ${JSON.stringify(said)}`)
  if ((await card.locator("input").count()) !== 0)
    failures.push("the question card still holds a form")
  for (const field of QUESTION.fields)
    if (!said.includes(field.prompt))
      failures.push(`the question card does not list ${JSON.stringify(field.prompt)}`)
  await card.locator("[data-question-answer]").click()
  const view = page.locator("[data-decisions-view]")
  const pages = QUESTION.fields.map((field) =>
    view.locator(`[data-decisions-decide]`, {
      has: page.getByText(field.prompt, { exact: true }),
    }),
  )
  if (!(await until(pages[0]))) {
    failures.push("Answer did not open Needs you on the question's first page")
    return
  }
  const first = await pages[0].getAttribute("data-decisions-decide")
  await measureDecisions(page, first, "on a question's page", failures)
  const picks = QUESTION.fields.map(
    (field, index) => field.options[index % field.options.length],
  )
  for (const [index, field] of QUESTION.fields.entries()) {
    const shown = pages[index]
    if (!(await until(shown))) {
      failures.push(`Needs you did not move on to ${JSON.stringify(field.prompt)}`)
      return
    }
    const of = ((await shown.innerText()) ?? "").replace(/\s+/g, " ")
    if (!of.includes(`${index + 1} of ${QUESTION.fields.length}`))
      failures.push(
        `the page for ${JSON.stringify(field.prompt)} does not say ${index + 1} of ${QUESTION.fields.length}`,
      )
    await shown.locator(`[data-decisions-choice="${picks[index].label}"] input`).click()
    await shown.locator("[data-decisions-send]").click()
    if (index < QUESTION.fields.length - 1) {
      await sleep(300)
      if (!(await rowQuestions())?.length)
        failures.push("deciding one page sent the question before the last")
    }
  }
  const { turn } = await settled(run, conversationId, seen, asking, "completed", failures)
  const reply = turn ? JSON.stringify(turn) : ""
  for (const pick of picks)
    if (!reply.includes(pick.value))
      failures.push(`the agent's answer does not carry ${JSON.stringify(pick.value)}`)
  if (!(await waitFor(async () => !(await rowQuestions())?.length, 15_000)))
    failures.push("the list row still lists the answered question")
  const answered = view.locator("[data-decisions-answered]", {
    hasText: picks.at(-1).label,
  })
  if (!(await until(answered)))
    failures.push("Needs you does not list the answered question once it went")
  const offered = await view
    .locator("[data-decisions-decide]")
    .evaluateAll(
      (all, id) => all.some((each) => each.dataset.decisionsDecide === id),
      first,
    )
  if (offered) failures.push("Needs you still offers the question that was answered")
  await page.keyboard.press("Escape")
  await openStressConversation(page, run.main.id, run.main.title)
}
