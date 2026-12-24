import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { publish, readArtifact, writeFile } from "../steps/artifacts.ts"
import { sameAsk } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ARTSTORE-025",
    scenario: "a-link-lasts-until-it-is-taken-away",
    needs: ["world.local", "agent.mock", "artifact.agent"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const made = await openChat(owner)
    await runTurn(
      owner,
      agent,
      made,
      "publish the plan",
      [writeFile("outputs/plan.md", "# The plan\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, made, "plan.md")
    assert.ok(plan)
    const { artifactId } = plan
    const other = await openChat(owner)
    await runTurn(owner, agent, other, "hello", [], "hello", abort)

    const link = { requestId: randomUUID(), artifactId, conversationId: other }
    assert.equal(
      (await owner.calls.artifacts.linkSession(...sameAsk(link))).applied,
      true,
    )
    assert.equal(
      (await owner.calls.artifacts.linkSession(...sameAsk(link))).applied,
      true,
      "a lost answer",
    )
    assert.equal(
      (await owner.calls.artifacts.linkSession({ ...link }, { requestId: randomUUID() }))
        .applied,
      false,
      "it was linked already",
    )
    assert.deepEqual(
      (await owner.calls.artifacts.listSessions({ artifactId })).chats.map((each) => [
        each.conversationId,
        each.made,
      ]),
      [
        [made, true],
        [other, false],
      ],
    )
    const read = await runTurn(
      owner,
      agent,
      other,
      "read the plan",
      [readArtifact(artifactId, {}, { save: "read" })],
      "read version ${read.version}",
      abort,
    )
    assert.equal(read, "read version 1", "the linked chat's agent reads it")

    const unlink = { requestId: randomUUID(), artifactId, conversationId: other }
    assert.equal(
      (await owner.calls.artifacts.unlinkSession(...sameAsk(unlink))).applied,
      true,
    )
    assert.equal(
      (await owner.calls.artifacts.linkSession({ ...link }, { requestId: randomUUID() }))
        .applied,
      true,
    )
    await owner.calls.artifacts.unlinkSession(...sameAsk(unlink))
    assert.equal(
      (await artifactsNamed(owner, other, "plan.md")).length,
      1,
      "an unlink sent again does not undo a later link",
    )
    assert.equal((await artifactsNamed(owner, made, "plan.md")).length, 1)
    assert.equal(
      await refusal(
        owner.calls.artifacts.linkSession(
          { artifactId, conversationId: randomUUID() },
          { requestId: randomUUID() },
        ),
      ),
      "conversation_not_found",
    )
  },
)
