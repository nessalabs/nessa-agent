import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-009",
    scenario: "comment-pages-fit-the-frame",
    needs: ["world.local", "agent.mock", "artifact.comments"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\\n\\nOne.\\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const long = (mark: string) => mark.repeat(4096)
    const threads: string[] = []
    for (let n = 0; n < 9; n += 1) {
      const { comment } = await owner.calls.artifacts.addComment(
        {
          conversationId: chat,
          artifactId: plan.artifactId,
          version: 1,
          text: long(String(n)),
        },
        { requestId: randomUUID() },
      )
      threads.push(comment.commentId)
    }
    const replies: string[] = []
    for (let n = 0; n < 10; n += 1) {
      const answer = await owner.calls.artifacts.addReply(
        {
          conversationId: chat,
          artifactId: plan.artifactId,
          commentId: threads[0] ?? "",
          text: long("r"),
        },
        { requestId: randomUUID() },
      )
      assert.equal(
        answer.comment.replies.length,
        1,
        "a write answers only the reply it wrote",
      )
      assert.equal(answer.comment.replyCount, n + 1)
      replies.push(answer.comment.replies[0]?.replyId ?? "")
    }
    const seen: string[] = []
    let cursor: string | undefined
    let pages = 0
    let first: Awaited<ReturnType<typeof owner.calls.artifacts.listComments>> | undefined
    do {
      const page = await owner.calls.artifacts.listComments({
        conversationId: chat,
        artifactId: plan.artifactId,
        ...(cursor === undefined ? {} : { cursor }),
      })
      first ??= page
      seen.push(...page.comments.map((comment) => comment.commentId))
      cursor = page.next
      pages += 1
    } while (cursor !== undefined && pages < 20)
    assert.deepEqual(seen, threads, "every thread once, in creation order")
    assert.ok(pages > 1, "the threads take more than one page")
    const busy = first?.comments[0]
    assert.ok(busy)
    assert.equal(busy.replyCount, 10)
    assert.ok(busy.earlier, "replies that do not fit are named")
    const shown = busy.replies.map((reply) => reply.replyId)
    const older: string[] = []
    let before: string | undefined = busy.earlier
    while (before !== undefined) {
      const page = await owner.calls.artifacts.listReplies({
        conversationId: chat,
        artifactId: plan.artifactId,
        commentId: busy.commentId,
        before,
      })
      older.unshift(...page.replies.map((reply) => reply.replyId))
      before = page.earlier
    }
    assert.deepEqual([...older, ...shown], replies, "every reply once, oldest first")
  },
)
