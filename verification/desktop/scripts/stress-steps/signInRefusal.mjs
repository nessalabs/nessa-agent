import { STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { join } from "node:path"
import { log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { ended, expectShown, prompt, send, settled } from "../lib/stress-shared.mjs"

export default async function signInRefusalStep(run, step, failures) {
  const text = prompt(run, step.expired ? STRESS.loginExpired : STRESS.signIn, step)
  const seen = await send(run, run.main.id, text, failures)
  const settledTurn = await settled(run, run.main.id, seen, text, "failed", failures)
  if (!settledTurn.turn) return
  if (settledTurn.turn.authenticationRequired !== true)
    failures.push(
      `the gateway did not publish the ${step.expired ? "expired login" : "-32000 refusal"} as authentication required`,
    )
  if (settledTurn.turn.error)
    failures.push(`a sign-in refusal kept a diagnostic: ${settledTurn.turn.error}`)
  const view = await run.client.conversation.read(run.main.id)
  // A sign-in failure fails the same way however often it is sent: the
  // gateway does not resume it, so the person sees it once.
  // A resume is a second copy of the message, marked retried, that comes
  // after the first one fails; give the gateway time to start one.
  const resumed = await waitFor(
    async () =>
      (await run.client.conversation.read(run.main.id)).messages.filter(
        (each) => each.userText === text,
      ).length > 1,
    10_000,
  )
  if (resumed) failures.push("a sign-in refusal resumed the turn")
  const environment = view.lease?.environment
  const name = run.stack.agent === "codex" ? "Codex" : "Claude"
  // Every gateway runs only its own agents (ADR 1417): the run was here,
  // and this computer's own sign-in is what is offered.
  if (environment !== undefined && environment !== "here")
    failures.push(`the refused run's lease says it ran on ${environment}, not here`)
  const label = `Sign in to ${name}`
  await expectShown(run.page, `Your ${name} login expired`, failures)
  if (run.evidence)
    await run.page
      .screenshot({
        path: join(run.evidence, `sign-in-${run.engine}-r${step.index}.png`),
      })
      .catch((error) => log(`sign-in screenshot: ${error.message.split("\n")[0]}`))
  if ((await run.page.locator(".provider-sign-in").count()) !== 1)
    failures.push("the sign-in card is not shown exactly once")
  if (
    (await run.page
      .locator(".provider-sign-in button.is-quiet")
      .textContent()
      .catch(() => null)) !== "Try again"
  )
    failures.push("the sign-in card offers no Try again")
  const button = run.page.locator(".provider-sign-in [data-action=sign-in]")
  const said = await button
    .first()
    .textContent({ timeout: 10_000 })
    .catch(() => null)
  if (said !== label)
    failures.push(
      `the sign-in card offers "${said}" for a run in ${environment ?? "no lease"}, not "${label}"`,
    )
  // Try again, pressed as the person presses it, sends the refused words
  // once as a new message. The agent is still signed out, so that message
  // is refused the same way: one new card for it, the old one retired, and
  // still no resume.
  const before = (await run.client.conversation.read(run.main.id)).messages
  const firstId = before.find((each) => each.userText === text)?.executionId
  await run.page.locator(".provider-sign-in button.is-quiet").click()
  const again = await waitFor(async () => {
    const copies = (await run.client.conversation.read(run.main.id)).messages.filter(
      (each) => each.userText === text && each.executionId !== firstId,
    )
    return copies.length > 0 && ended(copies[0]) ? copies : undefined
  }, 30_000)
  if (!again) {
    failures.push("Try again did not send the refused message as a settled new message")
    return
  }
  if (again.length !== 1)
    failures.push(`Try again sent the refused message ${again.length} times`)
  if (again[0].retried) failures.push("Try again's message is marked as a resume")
  if (again[0].authenticationRequired !== true)
    failures.push("Try again's message was not refused for sign-in")
  if (
    await waitFor(
      async () =>
        (await run.client.conversation.read(run.main.id)).messages.filter(
          (each) => each.userText === text,
        ).length > 2,
      10_000,
    )
  )
    failures.push("Try again's refusal resumed the turn")
  const shown = await waitFor(
    async () => (await run.page.locator(".provider-sign-in").count()) === 1,
    10_000,
  )
  if (!shown) failures.push("the sign-in card is not shown exactly once after Try again")
}
