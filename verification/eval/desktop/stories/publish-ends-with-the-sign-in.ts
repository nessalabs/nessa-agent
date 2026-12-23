import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInAgain, signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "PAGEPUB-022",
    scenario: "signing-out-halfway-publishes-nothing-more",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    try {
      const env = { NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory) }
      await world.server.restart({ env })
      const person = await people.owner.client()
      await signInToPages(person, abort)
      const owner = await people.owner.app()
      const chat = await openChat(owner)
      const steps = [writeFile("plan.md", "# Trip plan\n"), publish("plan.md")]
      const agent = world.agent("codex")
      await runTurn(owner, agent, chat, "write the plan", steps, "written", abort)
      const [plan] = await artifactsNamed(owner, chat, "plan.md")
      assert.ok(plan)
      const publishes = () =>
        owner.calls.cloud.publishPage(
          {
            artifactId: plan.artifactId,
            version: 1,
            first: {
              name: "plan",
              access: "public",
              options: { copies: false, searchable: false },
              together: false,
            },
          },
          { requestId: "publish-the-plan" },
        )

      const answer = cloud.holdNextPageAnswer()
      const refused = assert.rejects(publishes())
      await answer.arrived
      const leaving = person.calls.cloud.disconnect()
      await waitFor(
        () =>
          owner.calls.cloud.listPages().then(
            () => "answered",
            () => "refused",
          ),
        (list) => list === "refused",
        abort,
        "pages to be refused while the person leaves",
      )
      answer.release()
      await refused
      await leaving
      const [page] = cloud.pages()
      assert.ok(page)
      assert.equal(cloud.live(page.page), undefined, "nothing went live after leaving")

      await signInAgain(person, abort)
      await publishes()
      assert.equal(cloud.pages().length, 1, "the page is made once")
      assert.equal(cloud.switches.length, 1)
    } finally {
      await cloud.close()
    }
  },
)
