import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, revise, runTurn } from "../artifacts.ts"
import { publish, publishAs, writeFile } from "../steps/artifacts.ts"

const PATH = "outputs/plan.md"

export default story(
  {
    rule: "ARTIFACT-004",
    scenario: "replacement-needs-replace",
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
      [writeFile(PATH, "# Plan\n\nOne.\n"), publish(PATH)],
      "published",
      abort,
    )
    const [plan] = await artifactsNamed(owner, chat, "plan.md")
    assert.ok(plan)
    const id = plan.artifactId
    await revise(owner, chat, id, 1, "# Plan\n\nOne, said the person.\n")

    const said = await runTurn(
      owner,
      agent,
      chat,
      "replace the plan",
      [
        writeFile(PATH, "# Plan\n\nTwo.\n"),
        publish(PATH, undefined, { save: "bare", keepErrors: true }),
        publish(
          PATH,
          { artifactId: id, baseVersion: 2 },
          { save: "unsaid", keepErrors: true },
        ),
        publish(
          PATH,
          { artifactId: id, baseVersion: 1, replace: true },
          { save: "stale", keepErrors: true },
        ),
        writeFile("outputs/plain.txt", "Two, as plain text.\n"),
        publishAs("outputs/plain.txt", "plan.md", { save: "retyped", keepErrors: true }),
        publish(
          PATH,
          { artifactId: id, baseVersion: 2, replace: true },
          { save: "done" },
        ),
      ],
      "replace ${bare.error} ${unsaid.error} ${stale.error} ${retyped.error} ${done.version}",
      abort,
    )
    assert.ok(
      said.includes(
        "replace replace_required replace_required revision_moved replace_required 3",
      ),
      said,
    )
    const [after] = await artifactsNamed(owner, chat, "plan.md")
    assert.equal(after?.artifactId, id)
    assert.equal(after?.version, 3)
    assert.equal(after?.source.kind, "lease")
  },
)
