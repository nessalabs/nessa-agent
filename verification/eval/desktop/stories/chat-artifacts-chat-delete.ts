import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { libraryRows } from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import { sameAsk } from "../../src/client-steps.ts"

export default story(
  {
    rule: "ARTIFACT-011",
    scenario: "chat-delete-keeps-or-takes-artifacts",
    needs: ["world.local", "agent.mock", "artifact.comments", "artifact.library"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const published = async (name: string) => {
      const chat = await openChat(owner)
      await runTurn(
        owner,
        world.agent("codex"),
        chat,
        `publish ${name}`,
        [writeFile(`outputs/${name}`, `# ${name}\n`), publish(`outputs/${name}`)],
        "published",
        abort,
      )
      const [artifact] = await artifactsNamed(owner, chat, name)
      assert.ok(artifact)
      return { chat, artifactId: artifact.artifactId }
    }
    const kept = await published("kept.md")
    const taken = await published("taken.md")
    const comment = {
      conversationId: kept.chat,
      requestId: randomUUID(),
      artifactId: kept.artifactId,
      version: 1,
      text: "stays with the artifact",
    }
    await owner.calls.artifacts.addComment(...sameAsk(comment))

    await owner.calls.sessions.delete({ conversationId: kept.chat })
    await owner.calls.sessions.delete({
      conversationId: taken.chat,
      deleteArtifacts: true,
    })

    const { rows, whole } = await libraryRows(owner)
    assert.equal(whole, true)
    assert.deepEqual(
      rows.map((row) => [row.name, row.artifactId, row.conversationId, row.reach]),
      [["kept.md", kept.artifactId, undefined, "own"]],
      "the artifact outlives its chat, unless it was asked to go too",
    )
    assert.equal(
      await refusal(
        owner.calls.artifacts.addComment({ ...comment }, { requestId: randomUUID() }),
      ),
      "conversation_deleted",
      "no comment is written through a deleted chat",
    )
  },
)
