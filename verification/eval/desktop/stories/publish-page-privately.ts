import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { startPagesCloud } from "../pages-cloud.ts"
import { signInToPages } from "../pages/share-box.ts"
import { createChatInWindow } from "../pages/workspace.ts"
import { end, publish, publishPage, say, writeFile } from "../steps/artifacts.ts"
import { askToPublish } from "../steps/pages.ts"

const FIRST = "<!doctype html><title>Surprise party</title><p>Hide at six</p>\n"
const SECOND = "<!doctype html><title>Surprise party</title><p>Hide at seven</p>\n"
const SECRETS = ["Surprise party", "Hide at", "surprise.html"]

export default story(
  {
    rule: "PAGEPUB-016",
    scenario: "a-private-page-leaves-only-locked",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPagesCloud(() => world.clock.wallNow())
    try {
      await world.server.restart({
        env: {
          NESSA_CLOUD_APP: cloud.writeConfig(world.server.directory),
        },
      })
      const owner = await people.owner.client()
      await signInToPages(owner, abort)
      const client = await people.owner.app()
      const agent = world.agent("codex")
      const { page } = await people.owner.window("chromium")
      const chat = await createChatInWindow(
        page,
        client,
        agent,
        "open chat for a private page",
        "ready to publish",
        abort,
      )
      const allow = (text: string) =>
        askToPublish({ cloud, client, page, chat, text, answer: "allow", abort })

      await agent.queueTurn({
        steps: [
          writeFile("surprise.html", FIRST),
          publish("surprise.html", undefined, { save: "kept" }),
          publishPage(
            "${kept.artifactId}",
            { access: "private" },
            { save: "page", keepErrors: true },
          ),
          say("First try: ${page.error}"),
          end,
        ],
      })
      const refused = await allow("publish the party privately")
      assert.ok(refused.includes("First try: account_key_missing"), refused)
      assert.deepEqual(cloud.pages(), [], "without a key nothing leaves this computer")

      const { code } = await owner.calls.account.createVaultRecoveryCode()
      await owner.calls.account.confirmVaultRecoveryCode({ code })
      await owner.calls.cloud.createAccountKey({}, { requestId: "make" })
      await waitFor(
        () => owner.calls.cloud.getAccountKeyStatus(),
        (status) => status.state === "ready",
        abort,
        "the account key to be ready",
      )

      const artifact = (
        await client.calls.sessions.get({ conversationId: chat })
      ).artifacts?.find((each) => each.name === "surprise.html")
      assert.ok(artifact, "the chat keeps the page's artifact")
      await agent.queueTurn({
        steps: [
          publishPage(artifact.artifactId, { access: "private" }, { save: "page" }),
          say("Version ${page.version}"),
          end,
        ],
      })
      const said = await allow("try it again")
      assert.ok(said.includes("Version 1"), said)
      const [made, ...others] = cloud.pages()
      assert.ok(made)
      assert.deepEqual(others, [], "one artifact has one page")

      const locked = () => {
        const live = cloud.live(made.page)
        assert.equal(live?.mode, "private")
        for (const { path } of live.files) {
          const bytes = cloud.served(made.page, path)
          assert.ok(bytes)
          for (const secret of SECRETS) assert.ok(!bytes.includes(secret))
        }
        const told = JSON.stringify([live, made, cloud.keys.bodies])
        for (const secret of SECRETS) assert.ok(!told.includes(secret))
        return live
      }
      const first = locked()
      const [key, ...more] = cloud.keys.artifactKeys
      assert.ok(key)
      assert.deepEqual(more, [], "one page has one key")
      assert.deepEqual(first.key, key.key)
      assert.equal(key.use, "page")
      assert.deepEqual(
        key.holders.map(({ holder }) => holder.kind),
        ["account"],
      )

      await agent.queueTurn({
        steps: [
          writeFile("surprise.html", SECOND),
          publish("surprise.html", {
            artifactId: artifact.artifactId,
            baseVersion: 1,
            replace: true,
          }),
          publishPage(artifact.artifactId, undefined, { save: "update" }),
          say("Version ${update.version}"),
          end,
        ],
      })
      const updated = await allow("an hour later")
      assert.ok(updated.includes("Version 2"), updated)
      const second = locked()
      assert.deepEqual(second.key, first.key, "a new version keeps the page's key")
      assert.equal(cloud.keys.artifactKeys.length, 1)
      assert.notDeepEqual(second.files, first.files)
    } finally {
      await cloud.close()
    }
  },
)
