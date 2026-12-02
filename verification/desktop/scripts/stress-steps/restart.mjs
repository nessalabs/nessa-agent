import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import {
  INSTANCE,
  expectShown,
  fold,
  pageText,
  prompt,
  send,
  untilTurn,
} from "../lib/stress-shared.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "restarts",
  default: 1,
  what: "gateway restarts during a running turn (crash or shutdown)",
  shuffled: 70,
}

/**
 * restart: the gateway is killed (crash) or stopped (shutdown) mid-turn
 * and started again; the turn is resumed and the window follows
 */
export default async function restartStep(run, step, failures) {
  const text = prompt(run, STRESS.cut, step)
  await run.exclusive(async () => {
    const seen = await send(run, run.main.id, text, failures)
    await expectShown(run.page, SAYS.pausing, failures)
    // It may wait behind a turn of the agent's own, such as a thread's report.
    const { turn, view } = await untilTurn(
      run,
      run.main.id,
      { text },
      (current) => current.status === "running",
      60,
    )
    if (turn?.status !== "running") {
      failures.push(
        `the turn to cut off is ${turn?.status ?? "missing"}, not running: ${JSON.stringify(
          {
            messages: view?.messages
              .filter((each) => !seen.has(each.executionId))
              .map((each) => [each.status, each.userText.slice(0, 60)]),
            pending: view?.pending?.length,
          },
        )}`,
      )
      return
    }
    await run.restartConsole.during(run.opened, async () => {
      const before = failures.length
      const old = run.client
      run.restarts += 1
      await run.stack.gateway.restart(step.signal)
      old.close()
      run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
      // The cut-off turn is carried on by a successor: a notice, then the same text.
      const resumed = await waitFor(async () => {
        const view = await run.client.conversation.read(run.main.id)
        return view.messages.find(
          (each) =>
            !seen.has(each.executionId) &&
            each.retried === true &&
            each.userText === text &&
            each.status === "completed",
        )
      }, 90_000)
      if (!resumed) {
        const view = await run.client.conversation.read(run.main.id).catch(() => null)
        failures.push(
          `the cut-off turn was not resumed after ${step.signal}: ${JSON.stringify(
            view?.messages
              .filter((each) => !seen.has(each.executionId))
              .map((each) => [each.status, each.userText.slice(0, 60)]),
          )}`,
        )
        return
      }
      // The window shows the person's own words, marked Retried, and never
      // the notice written for the agent as theirs (UI audit #2).
      const resumedInWindow = await waitFor(async () => {
        const text = await pageText(run.page)
        return (
          text.includes(fold(resumed.userText)) &&
          text.includes(fold(SAYS.resumed)) &&
          (await run.page.locator('[data-role="user"] [data-retry]').count()) > 0
        )
      }, 60_000)
      const notices = await run.page
        .locator('[data-role="user"] .workspace-bubble')
        .allInnerTexts()
      if (
        notices.some((said) =>
          /^\[(Nessa restarted|Your last turn|This message did not reach)/.test(said),
        )
      )
        failures.push(
          "the window shows the agent's resume notice as the person's message",
        )
      if (!resumedInWindow)
        failures.push(
          "the window does not show the current resumed turn and its completion",
        )
      return failures.length === before
    })
  })
}
