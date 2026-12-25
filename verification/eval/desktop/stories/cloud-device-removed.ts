import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, revise, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInAgain, signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PAGE = (words: string) => `<!doctype html><title>Party</title><p>${words}</p>\n`

export default story(
  {
    rule: "CLOUDCALL-011",
    scenario: "signed-in-published-and-removed",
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
      const { code } = await person.account.createVaultRecoveryCode()
      await person.account.confirmVaultRecoveryCode({ code })
      await person.cloud.createAccountKey({}, { requestId: "make" })
      const owner = await people.owner.app()
      const chat = await openChat(owner)
      const agent = world.agent("codex")
      const said = "It is there."
      const steps = [writeFile("party.html", PAGE("at six")), publish("party.html")]
      await runTurn(owner, agent, chat, "Plan a party", steps, said, abort)
      const [party] = await artifactsNamed(owner, chat, "party.html")
      assert.ok(party)
      const { artifactId } = party
      const { page } = await owner.cloud.publishPage(
        {
          artifactId,
          version: 1,
          first: {
            access: "link",
            options: { copies: false, searchable: false },
            together: false,
          },
        },
        { requestId: "first" },
      )
      const { pageId, link, revision: change } = page.summary
      assert.ok(link)
      const online = cloud.live(pageId)

      const later = PAGE("at seven")
      await revise(owner, chat, artifactId, 1, later, "later", "text/html")
      const updates = (requestId: string, expectedChange: number) =>
        owner.cloud.publishPage(
          {
            artifactId,
            version: 2,
            pageId,
            ifRevision: expectedChange,
          },
          { requestId },
        )
      const answer = cloud.holdNextPageAnswer()
      const second = updates("second", change)
      const refused = assert.rejects(second)
      await Promise.race([answer.arrived, second])
      cloud.devices.removesAll()
      answer.release()
      await refused
      await waitFor(
        () => person.cloud.getStatus(),
        (status) => status.state === "disconnected",
        abort,
        "the gateway to hear that this computer was removed",
      )
      await assert.rejects(owner.cloud.getPage({ pageId }))
      assert.deepEqual(cloud.live(pageId), online, "what is online stays")

      await signInAgain(person, abort)
      const back = (await owner.cloud.getPage({ pageId })).page.summary
      assert.equal(back.link, link, "the link is the same")
      await updates("third", back.revision)
      assert.equal(cloud.switches.length, 2, "each version went online once")
      assert.equal(cloud.pages().length, 1)
    } finally {
      await cloud.close()
    }
  },
)
