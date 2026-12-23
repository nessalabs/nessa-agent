import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const WORDS = "Day one in the old town."

export default story(
  {
    rule: "SHAREDDOC-017",
    scenario: "a-switch-takes-the-words-along",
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
      const { code } = await person.calls.account.createVaultRecoveryCode()
      await person.calls.account.confirmVaultRecoveryCode({ code })
      await person.calls.cloud.createAccountKey({}, { requestId: "make" })
      await waitFor(
        () => person.calls.cloud.getAccountKeyStatus(),
        (status) => status.state === "ready",
        abort,
        "the account key to be ready",
      )
      const owner = await people.owner.app()
      const agent = world.agent("codex")
      const chat = await openChat(owner)
      const steps = [
        writeFile("plan.md", `# Trip plan\n\n${WORDS}\n`),
        publish("plan.md"),
      ]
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
      const { pageId } = page.summary
      const wordsArrive = (room: string) =>
        waitFor(
          () => cloud.rooms.text(room),
          (text) => text.includes(WORDS),
          abort,
          "the words to be in the page's room",
        )
      const first = cloud.roomOf(pageId)
      const shared = await owner.calls.cloud.setPageLive(
        { pageId, expectedLiveChange: page.live.change, together: true },
        { requestId: "together" },
      )
      await wordsArrive(first)

      const hidden = await owner.calls.cloud.setPageAccess(
        { pageId, expectedChange: shared.page.summary.change, access: "private" },
        { requestId: "hide" },
      )
      const second = cloud.roomOf(pageId)
      assert.notEqual(second, first, "a switch gives the page a new room")
      assert.notEqual(cloud.rooms.text(second), "", "the new room is filled")
      assert.ok(!cloud.rooms.text(second).includes(WORDS), "nobody can read it there")
      assert.equal(cloud.live(pageId)?.mode, "private")
      assert.ok(!cloud.served(pageId, "index.html")?.includes(WORDS))

      await owner.calls.cloud.setPageAccess(
        {
          pageId,
          expectedChange: hidden.page.summary.change,
          access: "public",
          name: "plan",
        },
        { requestId: "show" },
      )
      const third = cloud.roomOf(pageId)
      assert.ok(![first, second].includes(third))
      await wordsArrive(third)
      assert.equal(cloud.live(pageId)?.mode, "public")
    } finally {
      await cloud.close()
    }
  },
)
