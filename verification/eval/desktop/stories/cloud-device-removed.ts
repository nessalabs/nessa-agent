import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { artifactsNamed, openChat, runTurn } from "../artifacts.ts"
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
      const { code } = await person.vault.makeRecoveryCode()
      await person.vault.confirmRecoveryCode(code)
      await person.accountKey.create({ requestId: "make" })
      const owner = await people.owner.app()
      const chat = await openChat(owner)
      const agent = world.agent("codex")
      const writes = async (words: string) => {
        const steps = [writeFile("party.html", PAGE(words)), publish("party.html")]
        await runTurn(owner, agent, chat, words, steps, words, abort)
      }
      await writes("Hide at six")
      const [party] = await artifactsNamed(owner, chat, "party.html")
      assert.ok(party)
      const { artifactId } = party
      const { page } = await owner.pages.publish({
        requestId: "first",
        artifactId,
        version: 1,
        first: {
          name: "party",
          access: "link",
          options: { copies: false, searchable: false },
          together: false,
        },
      })
      const { pageId, link, change } = page.summary
      assert.ok(link)
      const online = cloud.live(pageId)

      await writes("Hide at seven")
      const updates = (requestId: string, expectedChange: number) =>
        owner.pages.publish({
          requestId,
          artifactId,
          version: 2,
          pageId,
          expectedChange,
        })
      const answer = cloud.holdNextPageAnswer()
      const refused = assert.rejects(updates("second", change))
      await answer.arrived
      cloud.devices.removesAll()
      answer.release()
      await refused
      await waitFor(
        () => person.nessaCloud.status(),
        (status) => status.state === "disconnected",
        abort,
        "the gateway to hear that this computer was removed",
      )
      await assert.rejects(owner.pages.read({ pageId }))
      assert.deepEqual(cloud.live(pageId), online, "what is online stays")

      await signInAgain(person, abort)
      const back = (await owner.pages.read({ pageId })).page.summary
      assert.equal(back.link, link, "the link is the same")
      await updates("third", back.change)
      assert.equal(cloud.switches.length, 2, "each version went online once")
      assert.equal(cloud.pages().length, 1)
    } finally {
      await cloud.close()
    }
  },
)
