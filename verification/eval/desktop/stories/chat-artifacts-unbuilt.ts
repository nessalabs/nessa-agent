import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-014",
    scenario: "unbuilt-methods-answer-unavailable",
    needs: ["world.local", "agent.mock"],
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
      [writeFile("outputs/plan.md", "# Plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const named = { conversationId: chat, artifactId: plan.artifactId }
    const asks: readonly [string, () => Promise<unknown>][] = [
      ["artifact.get", () => owner.artifacts.get(named)],
      ["artifact.versions", () => owner.artifacts.versions(named)],
      ["artifact.comments", () => owner.artifacts.comments(named)],
      [
        "artifact.revise",
        () =>
          owner.artifacts.revise({
            ...named,
            requestId: randomUUID(),
            baseVersion: 1,
            upload: { digest: plan.digest, size: plan.size },
            replace: false,
          }),
      ],
      [
        "artifact.comment",
        () =>
          owner.artifacts.comment({
            ...named,
            requestId: randomUUID(),
            version: 1,
            text: "hi",
          }),
      ],
      [
        "artifact.reply",
        () =>
          owner.artifacts.reply({
            ...named,
            requestId: randomUUID(),
            commentId: "0".repeat(32),
            text: "hi",
          }),
      ],
      [
        "artifact.resolve",
        () =>
          owner.artifacts.resolve({
            ...named,
            requestId: randomUUID(),
            commentId: "0".repeat(32),
            resolved: true,
          }),
      ],
    ]
    for (const [method, ask] of asks) {
      assert.equal(await refusal(ask()), "method_unavailable", method)
    }
    assert.deepEqual(await artifactsNamed(owner, chat, "plan.md"), [plan])
  },
)
