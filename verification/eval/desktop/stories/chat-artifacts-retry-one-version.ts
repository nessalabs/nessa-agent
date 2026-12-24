import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, revise, runTurn } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { everyVersion } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ARTIFACT-002",
    scenario: "retry-makes-one-version",
    needs: ["world.local", "agent.mock", "artifact.versions"],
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
    const requestId = randomUUID()
    const first = await revise(
      owner,
      chat,
      plan.artifactId,
      1,
      "# Plan\n\nmine\n",
      requestId,
    )
    const again = await revise(
      owner,
      chat,
      plan.artifactId,
      1,
      "# Plan\n\nmine\n",
      requestId,
    )
    assert.deepEqual(again, first, "a retry is answered with the first answer")
    const { versions } = await everyVersion(owner, {
      conversationId: chat,
      artifactId: plan.artifactId,
    })
    assert.deepEqual(
      versions.map((each) => each.version),
      [1, 2],
      "the retry made no second version",
    )
    assert.equal(versions[1]?.source.kind, "person")
  },
)
