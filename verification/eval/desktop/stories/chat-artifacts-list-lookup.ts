import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, readText, runTurn } from "../artifacts.ts"
import { editArtifact, listArtifacts, publish, writeFile } from "../steps/artifacts.ts"

// ARTIFACT-017: in a later turn, with no artifactId in the person's message,
// the agent finds the document with list_artifacts and edits it.
export default story(
  {
    rule: "ARTIFACT-017",
    scenario: "agent-finds-artifact-in-later-turn",
    needs: [
      "world.local",
      "agent.mock",
      "artifact.versions",
      "artifact.comments",
      "artifact.agent",
    ],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const chat = await openChat(owner)
    // Two turns, so the plan's version is the newer by the gateway's clock.
    await runTurn(
      owner,
      agent,
      chat,
      "publish the notes",
      [writeFile("outputs/notes.md", "# Notes\n"), publish("outputs/notes.md")],
      "published",
      abort,
    )
    await runTurn(
      owner,
      agent,
      chat,
      "publish the plan",
      [writeFile("outputs/plan.md", "# Plan\n\nOne.\n"), publish("outputs/plan.md")],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    await owner.artifacts.comment({
      conversationId: chat,
      requestId: randomUUID(),
      artifactId: plan.artifactId,
      version: 1,
      text: "Is one enough?",
    })
    const said = await runTurn(
      owner,
      agent,
      chat,
      "add a second item to the plan",
      [
        listArtifacts({ save: "list" }),
        editArtifact(
          "${list.artifacts.0.artifactId}",
          [{ old: "One.", new: "One.\n\nTwo." }],
          {
            save: "edit",
          },
        ),
      ],
      "found ${list.artifacts.0.name} with ${list.artifacts.0.openThreads} open, then ${list.artifacts.1.name}, now ${edit.version}",
      abort,
    )
    assert.equal(said, "found plan.md with 1 open, then notes.md, now 2")
    assert.equal(await readText(owner, chat, "plan.md"), "# Plan\n\nOne.\n\nTwo.\n")
  },
)
