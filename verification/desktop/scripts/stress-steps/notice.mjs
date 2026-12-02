import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { openStressConversation } from "../lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { readWithReviews } from "../../../../scripts/conversation-smoke/reviews.mjs"
import { selectorFor } from "../lib/selectors.mjs"
import { unlockRequestedVault } from "../lib/vault.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import {
  answerCard,
  expectShown,
  hostNotices,
  noticeTakenBack,
  prompt,
  sameNotice,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "notices",
  default: 1,
  what: "reviews waiting in a conversation the window does not show: the host's notice opens it and is taken back once answered",
  shuffled: 380,
}

/**
 * notice: a review waits in another conversation, which the window does
 * not show: the host's system notice names its tool and the
 * conversation's title, opening it brings that conversation
 * up with its card, and answering there takes the notice back;
 * a second review there stays up across a reload of the
 * window, and is taken back once another client answers it
 */
export default async function noticeStep(run, step, failures) {
  const conversationId = randomUUID()
  run.checked.push(conversationId)
  await run.client.conversation.create({
    conversationId,
    agent: run.stack.agent,
    approvalMode: "ask",
  })
  // Named by a first turn: the gateway records a conversation's title just
  // after the agent takes its first message, and the scripted agent can
  // ask before that lands, which a model never does.
  const naming = prompt(run, STRESS.reply, step, " notice")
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
  // The person is on the main conversation: the review waits where the
  // window does not show it, and only the notice says so.
  const first = prompt(run, STRESS.permission, step, " notice")
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, first),
  )
  const posted = await noticePosted(run, conversationId, failures)
  if (!posted) return
  if (posted.notice.body !== title)
    failures.push(
      `the notice names ${JSON.stringify(posted.notice.body)}, not the conversation ${JSON.stringify(title)}`,
    )
  if (posted.notice.title !== `${posted.review.toolName} needs a decision`)
    failures.push(
      `the notice says ${JSON.stringify(posted.notice.title)}, not that ${posted.review.toolName} needs a decision`,
    )
  // The person clicks the notice: the host sends its event and the window
  // opens that conversation on its card.
  const listening = await run.page.evaluate(
    (id) => window.__fakeHostOpenNotice?.(id) ?? 0,
    conversationId,
  )
  if (listening !== 1)
    failures.push(`${listening} windows listened for an opened notice, not 1`)
  const opened = await run.page
    .locator(`${selectorFor.sessionListRowFor(conversationId)}[aria-selected=true]`)
    .waitFor({ timeout: 15_000 })
    .then(() => true)
    .catch(() => false)
  if (!opened) {
    failures.push("opening the notice did not bring its conversation up")
    return
  }
  await answerCard(run, conversationId, "allow", failures, "Report the rows")
  await noticeTakenBack(run, posted.notice, "answered in the window", failures)
  const { view: before } = await settled(
    run,
    conversationId,
    new Set(named?.messages.map((each) => each.executionId) ?? []),
    first,
    "completed",
    failures,
  )
  await expectShown(run.page, SAYS.allowed, failures)
  if (failures.length) return
  // Back on the main conversation, a second review there is answered by
  // another of the person's clients: the window was never shown it, and
  // its notice still goes.
  await openStressConversation(run.page, run.main.id, run.main.title)
  const second = prompt(run, STRESS.permission, step, " notice elsewhere")
  await run.client.conversation.submit(
    run.client.conversation.prepare(conversationId, second),
  )
  const again = await noticePosted(run, conversationId, failures, posted.notice)
  if (!again) return
  // The window is reloaded while that review waits. The gateway sends the
  // waiting set as soon as the new socket is up, before the window listens;
  // the window must still hand it to the host, which keeps the notice up.
  await run.page.reload()
  await run.page
    .locator(selectorFor.sessionListRowFor(run.main.id))
    .waitFor({ timeout: 30_000 })
  const kept = await waitFor(async () => {
    const notices = await hostNotices(run.page)
    return (
      notices !== null &&
      notices.syncs > 0 &&
      notices.up.some((each) => sameNotice(each, again.notice))
    )
  }, 15_000)
  if (!kept) {
    failures.push("after a reload the window did not hand the waiting review to the host")
    return
  }
  await unlockRequestedVault(run.client, run.page)
  await openStressConversation(run.page, run.main.id, run.main.title)
  const { permissionTargets } = await import("@nessa/client")
  const view = await readWithReviews(run.client, conversationId)
  const index = view.permissions.findIndex(
    (each) => each.permissionId === again.review.permissionId,
  )
  const deny = view.permissions[index]?.options.find((each) => each.effect === "deny")
  if (!deny) {
    failures.push("the second review offers no deny")
    return
  }
  await run.client.conversation.answer(permissionTargets(view)[index], deny.id)
  await noticeTakenBack(run, again.notice, "answered elsewhere", failures)
  await settled(
    run,
    conversationId,
    new Set(before?.messages.map((each) => each.executionId) ?? []),
    second,
    "completed",
    failures,
  )
}

/**
 * The notice the host shows for the review now waiting in `conversationId`,
 * and that review read in full; `null` (a failure noted) when none is up
 * within 30 s. `not` is a notice of the same conversation already settled.
 */
async function noticePosted(run, conversationId, failures, not = null) {
  let found = null
  await waitFor(async () => {
    const view = await readWithReviews(run.client, conversationId).catch(() => null)
    const review = view?.permissions[0]
    const notices = await hostNotices(run.page)
    const notice =
      review &&
      notices?.up.find(
        (each) =>
          each.conversationId === conversationId &&
          each.executionId === review.executionId &&
          each.permissionId === review.permissionId,
      )
    if (notice && !(not && sameNotice(notice, not))) found = { notice, review }
    return Boolean(found)
  }, 30_000)
  if (!found) failures.push(`no notice was posted for the review in ${conversationId}`)
  return found
}
