import assert from "node:assert/strict"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { projectOf, repository } from "../../turns/chats-with-a-base.ts"
import { asksToRun } from "../../turns/command-asks.ts"
import { replyText, waitForTurn } from "../../turns/turns.ts"
import { allowInPanel, inThePanel } from "../panel-questions.ts"

export default story(
  {
    rule: "PUSHREVIEW-005",
    scenario: "a-waiting-push-says-its-commits",
    needs: [
      "world.local",
      "world.window.chromium",
      "world.window.host",
      "agent.mock",
      "agent.mock.claude",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async (context) => {
    const { world, people, abort } = context
    const owner = await people.owner.app()
    const shop = repository(world.id)
    const away = mkdtempSync(join(tmpdir(), "nessa-eval-remote-"))
    try {
      shop.publish(join(away, "shop.git"))
      shop.commit({ "b.txt": "one\n" })
      shop.commit({ "c.txt": "two\n" })
      const projectId = await projectOf(owner, shop.folder, "Shop")
      await inThePanel(
        context,
        "chromium",
        "Waiting push",
        async ({ client, agent, conversationId: sessionId, panel, type }) => {
          const waiting = async () => {
            const { permissions } = await waitFor(
              () => client.sessions.get({ sessionId }),
              (view) => view.permissions.length > 0,
              abort,
              "the agent to ask",
            )
            const { reviewId } = permissions[0]!
            return (await client.chat.readReview({ sessionId, reviewId })).push
          }
          await agent.queueTurn({
            steps: [asksToRun("git push"), asksToRun("git status"), { do: "end" }],
          })
          const view = await client.sessions.get({ sessionId })
          const before = new Set(view.messages.map(({ turnId }) => turnId))
          await type("Send it.")
          const question = panel.getByRole("group", { name: "Push 2 commits to main?" })
          await question.waitFor()
          const push = await waiting()
          assert.deepEqual(
            { ...push, commits: push?.commits.map(({ title }) => title) },
            {
              remote: "origin",
              branch: "main",
              commits: ["more", "more"],
              more: 0,
              forced: false,
            },
          )
          await panel
            .locator(".question-dock")
            .getByRole("button", { name: "Details" })
            .click()
          for (const { id } of push!.commits)
            await panel.getByText(id.slice(0, 7)).first().waitFor()
          shop.commit({ "d.txt": "three\n" })
          const now = await waiting()
          assert.equal(now?.commits.length, 3, "a commit made while it waits is told")
          await question.getByRole("button", { name: "Not now" }).click()

          await panel
            .getByLabel("Command", { exact: true })
            .filter({ hasText: "git status" })
            .waitFor()
          assert.equal(await waiting(), undefined, "only a push says what it sends")
          await allowInPanel(panel, "Run this command?")
          const { turn } = await waitForTurn(
            client,
            sessionId,
            before,
            "Send it.",
            abort,
            "the turn to end",
          )
          assert.equal(replyText(turn), "Skipped git push. Ran git status. ")
        },
        "codex",
        projectId,
      )
    } finally {
      shop.remove()
      rmSync(away, { recursive: true, force: true })
    }
  },
)
