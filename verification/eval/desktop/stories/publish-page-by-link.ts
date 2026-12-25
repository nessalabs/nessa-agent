import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openArtifactInWindow, openChat, runTurn } from "../artifacts.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { pressInBox, shareBox, signInToPages } from "../pages/share-box.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const PARTY = "<!doctype html><title>Surprise party</title><p>Hide at six</p>\n"
const SECRETS = ["Surprise party", "Hide at"]

export default story(
  {
    rule: "PAGEPUB-023",
    scenario: "a-page-opens-by-its-link-and-leaves-only-locked",
    needs: ["world.local", "world.window.chromium", "agent.mock", "artifact.window"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    try {
      await world.server.restart({
        env: { NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory) },
      })
      const admin = await people.owner.client()
      await signInToPages(admin, abort)
      const { code } = await admin.account.createVaultRecoveryCode()
      await admin.account.confirmVaultRecoveryCode({ code })
      await admin.cloud.createAccountKey({}, { requestId: "make" })
      await waitFor(
        () => admin.cloud.getAccountKeyStatus(),
        (status) => status.state === "ready",
        abort,
        "the account key to be ready",
      )
      const owner = await people.owner.app()
      const chat = await openChat(owner)
      await runTurn(
        owner,
        world.agent("codex"),
        chat,
        "make the party page",
        [writeFile("party.html", PARTY), publish("party.html")],
        "published",
        abort,
      )
      const { page, errors } = await people.owner.window("chromium")
      await openArtifactInWindow(page, chat, "party.html", abort)
      await page
        .locator("[data-artifact-view]")
        .getByRole("button", { name: "Publish", exact: true })
        .click()
      page.setDefaultTimeout(20_000)
      const box = shareBox(page)
      await box.getByRole("button", { name: /^Who can open it/ }).click()
      await page.getByRole("menuitemradio", { name: "Anyone with the link" }).click()
      await pressInBox(page, "Publish")
      await box.getByText("Version 1 is live.", { exact: true }).waitFor()

      const [made, ...others] = cloud.pages()
      assert.ok(made)
      assert.deepEqual(others, [], "one press makes one page")
      const read = async () => {
        const { summary } = (await owner.cloud.getPage({ pageId: made.page })).page
        assert.equal(summary.access, "link")
        assert.ok(summary.link)
        const [address, key] = summary.link.split("#key=")
        assert.ok(address?.startsWith(`${made.url}_nessa/link/`), summary.link)
        assert.ok(key)
        return { address, key, change: summary.revision }
      }
      const first = await read()
      const live = cloud.live(made.page)
      assert.equal(live?.mode, "private")
      const sent = JSON.stringify([
        live,
        made,
        cloud.keys.bodies,
        ...live.files.map(({ path }) => cloud.served(made.page, path)),
      ])
      for (const secret of [...SECRETS, first.key]) assert.ok(!sent.includes(secret))
      const shown = await box.locator(".publish-link-address").textContent()
      assert.equal(shown, `${first.address}…`, "the box shows the link without its key")

      await pressInBox(page, "New link…")
      await pressInBox(page, "Make new link")
      await box.getByText("Version 1 is live.", { exact: true }).waitFor()
      const second = await read()
      assert.notEqual(second.address, first.address, "the link is another one")
      assert.equal(second.key, first.key, "what is online opens with it as it is")
      assert.deepEqual(cloud.live(made.page), live, "nothing is published again")
      assert.deepEqual(errors(), [])
    } finally {
      await cloud.close()
    }
  },
)
