import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-011",
    scenario: "chat-delete-removes-comments",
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
    const comment = {
      conversationId: chat,
      requestId: randomUUID(),
      artifactId: plan.artifactId,
      version: 1,
      text: "kept until the chat goes",
    }
    await owner.artifacts.comment(comment)
    await owner.conversation.delete(chat)
    assert.equal(
      await refusal(owner.artifacts.comment({ ...comment, requestId: randomUUID() })),
      "conversation_deleted",
      "no comment is written for a deleted chat",
    )
    assert.equal(
      await refusal(
        owner.artifacts.comments({ conversationId: chat, artifactId: plan.artifactId }),
      ),
      "conversation_deleted",
      "a deleted chat's comments are gone",
    )
  },
)
