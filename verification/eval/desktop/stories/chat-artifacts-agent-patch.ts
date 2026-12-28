import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, readText, revise, runTurn } from "../artifacts.ts"
import { editArtifact, publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "ARTIFACT-003",
    scenario: "agent-patch-keeps-person-edit",
    needs: ["world.local", "agent.mock", "artifacts.listVersions"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    await runTurn(
      owner,
      agent,
      chat,
      "publish the plan",
      [
        writeFile("outputs/plan.md", "# Plan\n\nOne.\n\nTwo.\n"),
        publish("outputs/plan.md"),
      ],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    await revise(
      owner,
      chat,
      plan.artifactId,
      1,
      "# Plan\n\nOne, said the person.\n\nTwo.\n",
    )

    const said = await runTurn(
      owner,
      agent,
      chat,
      "patch the plan",
      [
        editArtifact(plan.artifactId, [{ old: "Two.", new: "Two, said the agent." }], {
          save: "patched",
        }),
        editArtifact(plan.artifactId, [{ old: "Three.", new: "Four." }], {
          save: "missing",
          keepErrors: true,
        }),
        editArtifact(plan.artifactId, [{ old: "said", new: "wrote" }], {
          save: "twice",
          keepErrors: true,
        }),
      ],
      "edits ${patched.version} ${missing.error} ${twice.error}",
      abort,
    )
    assert.ok(said.includes("edits 3 edit_not_found edit_ambiguous"), said)
    assert.equal(
      await readText(owner, chat, "plan.md"),
      "# Plan\n\nOne, said the person.\n\nTwo, said the agent.\n",
      "the agent's patch keeps the person's edit",
    )
  },
)
