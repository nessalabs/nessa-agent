import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "SHAREDDOC-017",
    scenario: "disconnecting-leaves-the-room",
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
      const agent = world.agent("codex")
      const steps = [writeFile("plan.md", "# Trip plan\n"), publish("plan.md")]
      await runTurn(owner, agent, chat, "write the plan", steps, "written", abort)
      const [plan] = await artifactsNamed(owner, chat, "plan.md")
      assert.ok(plan)
      const { page } = await owner.calls.cloud.publishPage(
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
      const room = cloud.roomOf(page.summary.pageId)
      await owner.calls.cloud.setPageLive(
        {
          pageId: page.summary.pageId,
          expectedLiveChange: page.live.change,
          together: true,
        },
        { requestId: "together" },
      )
      await waitFor(
        () => cloud.rooms.text(room),
        (text) => text.includes("Trip plan"),
        abort,
        "the document to reach its room",
      )
      assert.equal(cloud.rooms.joined(room), 1)

      await person.calls.account.lockVault()
      assert.equal(cloud.rooms.joined(room), 1, "a locked vault keeps it shared")
      await person.calls.account.unlockVault({
        passphrase: "eval-pages-vault-passphrase",
      })

      await person.calls.cloud.disconnect()
      await waitFor(
        () => cloud.rooms.joined(room),
        (lines) => lines === 0,
        abort,
        "the gateway to leave the room",
      )
    } finally {
      await cloud.close()
    }
  },
)
