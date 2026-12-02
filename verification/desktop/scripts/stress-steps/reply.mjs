import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { css } from "../lib/selectors.mjs"
import {
  dock,
  expectShown,
  prompt,
  send,
  settled,
  waitForReadiness,
} from "../lib/stress-shared.mjs"

/**
 * reply: a plain turn; the window shows its echo
 */
export default async function replyStep(run, step, failures, sendBy) {
  const text = prompt(run, STRESS.reply, step, step.extra ?? "")
  const seen = await send(
    run,
    run.main.id,
    text,
    failures,
    undefined,
    dock(run.page),
    sendBy,
  )
  const { turn } = await settled(run, run.main.id, seen, text, "completed", failures)
  // A reply carried on behind a failure echoes the notice the agent was
  // given first; the person's own message is the text they sent.
  const echoed = turn?.retried ? "[" : text
  await expectShown(run.page, `${SAYS.echo}${echoed}`, failures)
  if ((await run.page.locator(`${css.sendFailure}, ${css.unsent}`).count()) > 0)
    failures.push("the window shows a send failure")
  // The message after a sign-in refusal supersedes it (ADR 501).
  if (
    step.after === "signIn" &&
    (await run.page.locator(".provider-sign-in").count()) > 0
  )
    failures.push("the sign-in card stayed after the next message")
  // A turn that worked replaces the refusal, so setup says what the
  // machine says again.
  if (step.after === "signIn") {
    const said = await waitForReadiness(run, run.readinessBaseline)
    if (said !== run.readinessBaseline)
      failures.push(
        `after a turn worked setup said ${said}, not ${run.readinessBaseline} as before the refusal`,
      )
  }
}
