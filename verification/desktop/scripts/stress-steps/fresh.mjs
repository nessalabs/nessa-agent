import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import { composerControls, css, keys } from "../lib/selectors.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import {
  openStressConversation,
  selectStressModel,
  selectedStressConversation,
} from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import {
  INSTANCE,
  expectShown,
  explain,
  fold,
  prompt,
  settled,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "fresh",
  default: 2,
  what: "conversations started from a new session's home in the window, their first message sent there",
  shuffled: 250,
}

/**
 * fresh: a conversation is started in the window, from a new
 * session's home, while `FRESH_BURST` others are started
 * through the gateway at the same moment; its first message is
 * sent and answered, and nothing the window or they sent is
 * refused
 */
export default async function freshStep(run, step, failures) {
  // A person starts a conversation the way the window does: a new
  // session's home, its first message typed and sent. The window creates
  // the conversation and sends that message itself, with no client library
  // in between. Meanwhile `FRESH_BURST` other conversations are created and
  // sent to at once, so the window's create and send arrive while many
  // other commands are still in flight: a gateway that refuses a command
  // for the commands around it, rather than queueing it, fails here.
  const text = prompt(run, STRESS.reply, step, ` fresh ${run.engine}`)
  // Spread over clients of their own: one socket takes only so many
  // requests at once, and what this step asks about is the gateway's whole.
  // Each conversation is also read on its own client, for the same reason.
  const clients = []
  const burst = []
  try {
    for (let n = 0; n < FRESH_CLIENTS; n += 1)
      clients.push(await connectClient(run.stack.gateway, INSTANCE, "panel"))
    for (let n = 0; n < FRESH_BURST; n += 1)
      burst.push(startedBeside(run, clients[n % FRESH_CLIENTS], step, n, failures))
    await run.page.keyboard.press(keys.newSession)
    const home = run.page.locator(`${css.focusedPane} ${css.paneHome}`)
    await home.locator(css.field).waitFor({ timeout: 15_000 })
    // Home has its own selection. Pick the named fixture through the window,
    // never inherit an unrelated default agent or substitute another model.
    const model = catalog.models.find((row) => row.modelId === run.stack.profile.model)
    await selectStressModel(run.page, home.locator(css.modelChip), model.displayName)
    await home.locator(css.field).fill(text)
    await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
    const conversationId = await waitFor(
      () => selectedStressConversation(run.page, text),
      30_000,
    )
    if (!conversationId) {
      failures.push("the conversation started in the window was never listed")
    } else {
      run.checked.push(conversationId)
      const { view } = await settled(
        run,
        conversationId,
        new Set(),
        text,
        "completed",
        failures,
      )
      if (view?.runtime?.model !== run.stack.profile.model)
        failures.push("the new window conversation did not use the exact fixture model")
      await expectShown(run.page, `${SAYS.echo}${text}`, failures)
    }
    // Answered or not, a send the window took and then failed says so
    // under its message.
    const refused = run.page.locator(`${css.sendFailure}, ${css.unsent}`)
    if ((await refused.count()) > 0)
      failures.push(
        `the first message of a new conversation failed: ${fold(await refused.first().innerText())}`,
      )
  } finally {
    // A step that threw leaves no burst running into the next one.
    await Promise.allSettled(burst)
    for (const client of clients) client.close()
  }
  await openStressConversation(run.page, run.main.id, run.main.title)
}

/**
 * How many other conversations the `fresh` step creates and sends to at the
 * same moment as the window's own first message: more than the sixteen
 * command owners the gateway once allowed at a time, which refused the
 * seventeenth as `conversation_storage_unavailable` instead of queueing it.
 */
const FRESH_BURST = 24

/** The clients that burst is spread over, each well within one socket's 16 requests at once. */
const FRESH_CLIENTS = 3

/**
 * One of the `fresh` step's other conversations: created and sent to on
 * `client`, then followed on it to its end. Registered for the rest check
 * before it is created, so one whose create took effect and lost its answer
 * is still swept.
 */
async function startedBeside(run, client, step, n, failures) {
  const conversationId = randomUUID()
  const first = prompt(run, STRESS.reply, step, ` burst ${n}`)
  try {
    await client.conversation.create({ conversationId, agent: run.stack.agent })
  } catch (error) {
    failures.push(
      `a conversation started beside the window's was refused: ${explain(error)}`,
    )
    return
  }
  // Once it exists the rest check sweeps it, even if the submit's answer is
  // lost while its turn runs.
  run.checked.push(conversationId)
  try {
    await client.conversation.submit(client.conversation.prepare(conversationId, first))
  } catch (error) {
    failures.push(
      `a conversation started beside the window's was refused: ${explain(error)}`,
    )
    return
  }
  await settled(
    { ...run, client },
    conversationId,
    new Set(),
    first,
    "completed",
    failures,
  )
}
