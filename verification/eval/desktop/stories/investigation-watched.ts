import assert from "node:assert/strict"
import { sendText, stopTurnOf } from "../../src/client-steps.ts"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"
import { artifactsNamed } from "../artifacts.ts"
import { INVESTIGATION, claim, openInvestigation } from "../investigation.ts"
import { showInvestigation } from "../steps/artifacts.ts"

export default story(
  {
    rule: "INVESTIGATE-007",
    scenario: "an-agent-investigates-while-a-person-watches",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async (parts) => {
    const { abort } = parts
    const { client, window, page, chat, shown, asks } = await openInvestigation(parts)
    const says = (state: string, now: string) =>
      waitFor(
        () =>
          shown
            .locator("header")
            .innerText()
            .catch(() => ""),
        (words) => words.startsWith(state) && words.trimEnd().endsWith(now),
        abort,
        `the page to say "${state}" and "${now}"`,
      )
    await says("Not finished", "Last looked at: the log of the last run")
    const first = page.locator('[data-claim="empty"]')
    await first.getByRole("button").first().click()
    await waitFor(
      () =>
        first
          .locator("[data-hit]")
          .textContent()
          .catch(() => null),
      (hit) => hit === "306:36:42 error: timed out waiting for a project",
      abort,
      "the line to open to line 3 of the log",
    )

    const made = await artifactsNamed(client, chat, INVESTIGATION)
    assert.equal(made.length, 1)
    const artifactId = made[0]?.artifactId
    assert.ok(artifactId)
    const agent = parts.world.agent("codex")
    await agent.queueTurn({
      steps: [
        showInvestigation({ artifactId, now: "what changed before it" }),
        { do: "wait-cancel" },
      ],
    })
    await sendText(client, chat, "keep looking")
    await says("Looking", "Now: what changed before it")
    const { executionTargets } = await nessaClient()
    const view = await client.sessions.get({ sessionId: chat })
    const running = view.messages.find((each) => each.userText === "keep looking")
    const target = executionTargets(view).find((each) => each.turnId === running?.turnId)
    assert.ok(target, "the turn can be stopped")
    await stopTurnOf(client, target)
    await says("Not finished", "Last looked at: what changed before it")

    const said = await asks(
      "what is the cause?",
      [
        showInvestigation(
          {
            artifactId,
            claims: [claim("cause", "A field is gone.", "missing field createdAt")],
          },
          { save: "wrong", keepErrors: true },
        ),
        showInvestigation({
          artifactId,
          state: "found",
          answer: "The made-up projects lack a field",
          claims: [
            claim("empty", "The list stays empty.", "timed out waiting for a project", [
              "cause",
            ]),
            claim("cause", "A field is missing.", "missing field ownBranches"),
          ],
        }),
      ],
      "refused: ${wrong.error}",
    )
    assert.match(said, /refused: quote_not_found/)
    await waitFor(
      () => shown.getAttribute("data-investigation"),
      (state) => state === "found",
      abort,
      "the open page to follow the new version by itself",
    )
    assert.equal(
      await shown.locator("h1").textContent(),
      "The made-up projects lack a field",
    )
    assert.equal(
      await first.locator("[data-hit]").count(),
      1,
      "the opened line stays open",
    )
    assert.deepEqual(
      await page
        .locator("[data-investigation-chain] [data-claim]")
        .evaluateAll((all) => all.map((each) => each.getAttribute("data-claim"))),
      ["empty", "cause"],
    )
    assert.equal((await artifactsNamed(client, chat, INVESTIGATION))[0]?.version, 4)

    assert.deepEqual(window.errors(), [])
  },
)
