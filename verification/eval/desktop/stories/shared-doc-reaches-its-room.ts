import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PLAN = "# Trip plan\n\nDay one in the old town.\n"

export default story(
  {
    rule: "SHAREDDOC-017",
    scenario: "a-document-turned-on-is-carried-to-its-room",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    try {
      const env = { NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory) }
      await world.server.restart({ env })
      await signInToPages(await people.owner.client(), abort)
      const owner = await people.owner.app()
      const chat = await openChat(owner)
      const agent = world.agent("codex")
      const steps = [writeFile("plan.md", PLAN), publish("plan.md")]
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
        (text) => text.includes("Day one in the old town."),
        abort,
        "the document to reach its room",
      )

      const [changes, joins] = [cloud.rooms.changes(room), cloud.rooms.joins(room)]
      await world.server.restart({ env })
      const again = await people.owner.client()
      await again.calls.account.unlockVault({ passphrase: "eval-pages-vault-passphrase" })
      await waitFor(
        () => cloud.rooms.joins(room),
        (count) => count > joins,
        abort,
        "the restarted gateway to join the room again",
      )
      assert.equal(cloud.rooms.changes(room), changes, "nothing is sent twice")
    } finally {
      await cloud.close()
    }
  },
)
