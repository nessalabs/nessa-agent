import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  ARTIFACT_ID,
  artifactsNamed,
  deleteArtifact,
  openChat,
  runTurn,
} from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PATH = "outputs/notes.txt"
const NAME = "notes.txt"

export default story(
  {
    rule: "ARTIFACT-001",
    scenario: "ids-and-versions",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const chat = await openChat(owner)

    const said = await runTurn(
      owner,
      agent,
      chat,
      "publish notes twice",
      [
        writeFile(PATH, "first\n"),
        publish(PATH, undefined, { save: "first" }),
        writeFile(PATH, "second\n"),
        publish(PATH, undefined, { save: "second" }),
      ],
      "ids ${first.artifactId}/${first.version} ${second.artifactId}/${second.version}",
      abort,
    )
    const [, firstId, firstVersion, secondId, secondVersion] =
      /ids ([0-9a-f]+)\/(\d+) ([0-9a-f]+)\/(\d+)/.exec(said) ?? []
    assert.match(firstId ?? "", ARTIFACT_ID, `publish_file answered ${said}`)
    assert.equal(secondId, firstId, "a name published again keeps its artifact")
    assert.equal(firstVersion, "1")
    assert.equal(secondVersion, "2")

    const [kept] = await artifactsNamed(owner, chat, NAME)
    assert.equal(kept?.artifactId, firstId)
    assert.equal(kept?.version, 2, "the chat shows the newest version")
    assert.equal(kept?.source.kind, "lease")
    assert.equal(
      kept?.actor.kind,
      "agent",
      "an agent's publish is recorded as the agent's",
    )

    await deleteArtifact(owner, firstId ?? "")
    assert.deepEqual(await artifactsNamed(owner, chat, NAME), [])

    await runTurn(
      owner,
      agent,
      chat,
      "publish notes after delete",
      [writeFile(PATH, "third\n"), publish(PATH)],
      "published again",
      abort,
    )
    const [again] = await artifactsNamed(owner, chat, NAME)
    assert.match(again?.artifactId ?? "", ARTIFACT_ID)
    assert.notEqual(again?.artifactId, firstId, "a deleted artifact's id is never reused")
    assert.equal(again?.version, 1, "a name published after delete starts a new artifact")
  },
)
