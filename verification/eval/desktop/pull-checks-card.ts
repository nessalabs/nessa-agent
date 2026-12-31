import assert from "node:assert/strict"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { withFakeGithub } from "../issues/fake-github.ts"
import { STEP_MS } from "../turns/turns.ts"
import { openPageChat } from "./page-chat.ts"
import { say } from "./steps/artifacts.ts"

const READ_AGAIN_MS = 45_000

export async function pullChecksInACard(
  context: CheckContext,
  engine: "chromium" | "webkit",
) {
  const { world, people, abort } = context
  await withFakeGithub(world, people, abort, async (github) => {
    const { fullName } = github.repository
    const chat = await openPageChat(context, engine)
    const { window, panel, errors, ask } = chat
    const cards = [window, panel].map((page) => page.locator("[data-view]"))
    const both = (words: string, timeout = STEP_MS) =>
      Promise.all(
        cards.map((card) => card.getByText(words, { exact: true }).waitFor({ timeout })),
      )
    try {
      await ask("tell me when the checks on my PR pass", [
        {
          do: "tool",
          title: "Show a view",
          call: {
            server: "nessa-agents",
            tool: "show_view",
            arguments: {
              kind: "checks",
              checks: { repository: fullName, number: 3 },
              fallback: "The checks of a pull request.",
            },
          },
        },
        say("Watching."),
      ])
      await both("Fix the export menu on Safari")
      await both("2 of 3 passed")
      await both("Waiting for Desktop stress")

      github.finishChecks("success")
      await both("All 3 checks passed", READ_AGAIN_MS)
      for (const card of cards)
        assert.equal(await card.getByText("Waiting for Desktop stress").count(), 0)

      const opened = panel.context().waitForEvent("page", { timeout: STEP_MS })
      await panel
        .getByRole("link", { name: `Open ${fullName} #3 on GitHub` })
        .click({ timeout: STEP_MS })
      const page = await opened
      await waitFor(
        () => page.url(),
        (url) =>
          url === `https://github.com/${fullName}/pull/3` ||
          url.startsWith("chrome-error"),
        abort,
        "the pull request to open",
      )
      assert.deepEqual(errors, [])
    } finally {
      await chat.close()
    }
  })
}
