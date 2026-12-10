import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PATH = "outputs/page.html"

export default story(
  {
    rule: "ARTIFACT-004",
    scenario: "replacement-needs-replace",
    needs: ["world.local", "agent.mock", "artifact.versions"],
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
      "publish the page",
      [writeFile(PATH, "<h1>One</h1>\n"), publish(PATH)],
      "published",
      abort,
    )
    const [page] = await artifactsNamed(owner, chat, "page.html")
    assert.ok(page)
    const id = page.artifactId

    const said = await runTurn(
      owner,
      agent,
      chat,
      "replace the page",
      [
        writeFile(PATH, "<h1>Two</h1>\n"),
        publish(PATH, undefined, { save: "bare", keepErrors: true }),
        publish(
          PATH,
          { artifactId: id, baseVersion: 1 },
          { save: "unsaid", keepErrors: true },
        ),
        publish(
          PATH,
          { artifactId: id, baseVersion: 0, replace: true },
          {
            save: "stale",
            keepErrors: true,
          },
        ),
        publish(
          PATH,
          { artifactId: id, baseVersion: 1, replace: true },
          { save: "done" },
        ),
      ],
      "replace ${bare.error} ${unsaid.error} ${stale.error} ${done.version}",
      abort,
    )
    assert.ok(
      said.includes("replace replace_required replace_required stale_version 2"),
      said,
    )
    const [after] = await artifactsNamed(owner, chat, "page.html")
    assert.equal(after?.artifactId, id)
    assert.equal(after?.version, 2)
  },
)
