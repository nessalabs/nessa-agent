import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  artifactsNamed,
  deleteArtifact,
  openChat,
  readText,
  runTurn,
} from "../artifacts.ts"
import { refusal } from "../conversations.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const SAME = "# Same bytes\n"

export default story(
  {
    rule: "ARTIFACT-008",
    scenario: "unpublish-takes-only-its-artifact",
    needs: ["world.local", "agent.mock"],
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
      "publish two names with the same bytes",
      [
        writeFile("outputs/left.md", SAME),
        publish("outputs/left.md"),
        writeFile("outputs/right.md", SAME),
        publish("outputs/right.md"),
      ],
      "published both",
      abort,
    )
    const [left] = await artifactsNamed(owner, chat, "left.md")
    const [right] = await artifactsNamed(owner, chat, "right.md")
    assert.ok(left && right, "both names are listed")
    assert.equal(left.digest, right.digest, "both hold the same bytes")
    assert.notEqual(left.artifactId, right.artifactId, "each name is its own artifact")

    await deleteArtifact(owner, left.artifactId)
    assert.deepEqual(await artifactsNamed(owner, chat, "left.md"), [])
    const [kept] = await artifactsNamed(owner, chat, "right.md")
    assert.equal(kept?.artifactId, right.artifactId, "the other artifact stays")
    assert.equal(kept?.digest, right.digest)
    assert.equal(
      await readText(owner, chat, "right.md"),
      SAME,
      "the bytes both names held are still held for the other",
    )

    assert.equal(
      await refusal(deleteArtifact(owner, left.artifactId)),
      "artifact_not_found",
      "a removed artifact cannot be removed again",
    )
  },
)
