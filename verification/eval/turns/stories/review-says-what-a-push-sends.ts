import assert from "node:assert/strict"
import { mkdtempSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { newChat, sendText } from "../../src/client-steps.ts"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"
import { projectOf, repository } from "../chats-with-a-base.ts"
import { replyText } from "../turns.ts"

const asksToRun = (command: string) => ({
  do: "permission",
  title: command,
  kind: "execute",
  rawInput: { command },
  allow: [{ do: "text", chunks: [`Ran ${command}. `] }],
  deny: [{ do: "text", chunks: [`Skipped ${command}. `] }],
})

export default story(
  {
    rule: "PUSHREVIEW-005",
    scenario: "a-waiting-push-says-its-commits",
    needs: ["world.local", "agent.mock", "agent.mock.claude"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const { permissionTargets } = await nessaClient()
    const codex = world.agent("codex")
    const shop = repository(world.id)
    const away = mkdtempSync(join(tmpdir(), "nessa-eval-remote-"))
    try {
      shop.publish(join(away, "shop.git"))
      shop.commit({ "b.txt": "one\n" })
      shop.commit({ "c.txt": "two\n" })
      const projectId = await projectOf(client, shop.folder)
      const { sessionId } = await newChat(client, {
        projectId,
        agent: codex.kind,
        base: { branch: "main", ownCopy: false },
        approvalMode: "ask",
      })
      const waiting = async (not?: string) => {
        const reviewId = await waitFor(
          async () =>
            (await client.sessions.get({ sessionId })).permissions.find(
              (each) => each.reviewId !== not,
            )?.reviewId,
          (found) => found !== undefined,
          abort,
          "the agent to ask",
        )
        return client.chat.readReview({ sessionId, reviewId: reviewId! })
      }
      const answer = async (
        review: Awaited<ReturnType<typeof waiting>>,
        effect: "allow" | "deny",
      ) => {
        const { turnId, permissionId, reviewId, options } = review
        const [target] = permissionTargets({
          sessionId,
          permissions: [{ reviewId, turnId, permissionId, options }],
        })
        const option = options.find((each) => each.effect === effect)
        assert.ok(target && option)
        await client.chat.answerReview(target, option.id)
      }

      await codex.queueTurn({
        steps: [asksToRun("git push"), asksToRun("git status"), { do: "end" }],
      })
      await sendText(client, sessionId, "Send it.")
      const push = await waiting()
      assert.deepEqual(
        {
          ...push.push,
          commits: push.push?.commits.map(({ title }) => title),
        },
        {
          remote: "origin",
          branch: "main",
          commits: ["more", "more"],
          more: 0,
          forced: false,
        },
      )
      shop.commit({ "d.txt": "three\n" })
      const again = await client.chat.readReview({ sessionId, reviewId: push.reviewId })
      assert.equal(again.push?.commits.length, 3, "a commit made while it waits is told")
      await answer(push, "deny")

      const status = await waiting(push.reviewId)
      assert.equal(status.push, undefined, "only a push says what it sends")
      await answer(status, "allow")
      const turn = await waitFor(
        async () => (await client.sessions.get({ sessionId })).messages[0]!,
        ({ status: now }) => now === "completed",
        abort,
        "the turn to end",
      )
      assert.equal(replyText(turn), "Skipped git push. Ran git status. ")
    } finally {
      shop.remove()
      rmSync(away, { recursive: true, force: true })
    }
  },
)
