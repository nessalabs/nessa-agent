import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { startPersonalCloud } from "../../desktop/personal-cloud.ts"
import { waitForTurn } from "../turns.ts"
import { walkThroughSignIn } from "../../desktop/sign-in-answer.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const PASSPHRASE = "eval chat file copies passphrase"
const PATH = "outputs/plan.md"

export default story(
  {
    rule: "COPY-024",
    scenario: "published-in-a-chat",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const cloud = await startPersonalCloud()
    try {
      const config = cloud.writeConfig(world.server.directory)
      await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
      const owner = await people.owner.client()
      await owner.calls.account.createVault({ passphrase: PASSPHRASE })
      const { signIn } = await owner.calls.cloud.signIn()
      assert.ok(signIn?.url !== undefined)
      await walkThroughSignIn(signIn.url)
      await waitFor(
        () => owner.calls.cloud.getStatus(),
        (status) => status.state === "connected",
        abort,
        "the pretend Nessa Cloud to be connected",
      )
      const { code } = await owner.calls.account.createVaultRecoveryCode()
      await owner.calls.account.confirmVaultRecoveryCode({ code })
      await owner.calls.cloud.createAccountKey({}, { requestId: "make" })
      await owner.calls.cloud.setCopy({ on: true }, { requestId: "on" })
      await waitFor(
        () => owner.calls.cloud.getCopyStatus(),
        (status) => status.state === "up_to_date",
        abort,
        "the copies to rest with nothing to send",
      )

      const { conversationId } = await newChat(owner, { agent: "codex" })
      const publishes = async (text: string, over: object = {}) => {
        const before = await owner.calls.sessions.get({ conversationId })
        const seen = new Set(before.messages.map(({ executionId }) => executionId))
        await world.agent("codex").queueTurn({
          steps: [
            { do: "write", path: PATH, text },
            {
              do: "tool",
              title: "publish_file",
              call: {
                server: "nessa-agents",
                tool: "publish_file",
                arguments: { path: PATH, ...over },
              },
              save: "published",
            },
            { do: "text", chunks: ["published"] },
            { do: "end" },
          ],
        })
        const prompt = `publish ${text.trim()}`
        await sendText(owner, conversationId, prompt)
        await waitForTurn(
          owner,
          conversationId,
          seen,
          prompt,
          abort,
          "the publishing turn",
        )
        const { artifacts = [] } = await owner.calls.sessions.get({ conversationId })
        assert.equal(artifacts.length, 1)
        return artifacts[0]?.artifactId ?? ""
      }
      const isCopied = (artifact: string, revision: number) =>
        waitFor(
          async () => cloud.copies.revisionOf(artifact),
          (seen) => seen >= revision,
          abort,
          `revision ${revision} of the copy`,
        )
      const readsBack = async (artifactId: string, version: number) => {
        const computerId = cloud.copies.gateway
        const { data } = await owner.calls.cloud.readCopy({
          computerId,
          artifactId,
          version,
          offset: 0,
        })
        return Buffer.from(data, "base64").toString("utf8")
      }

      const first = "the first secret plan\n"
      const second = "the second secret plan\n"
      const plan = await publishes(first)
      await isCopied(plan, 1)
      const { copies } = await owner.calls.cloud.findCopies({ artifactIds: [plan] })
      assert.deepEqual(copies, [{ artifactId: plan, state: "copied" }])
      assert.equal(await readsBack(plan, 1), first)

      const over = { artifactId: plan, baseVersion: 1, replace: true }
      assert.equal(await publishes(second, over), plan)
      await isCopied(plan, 2)
      await waitFor(
        () => owner.calls.cloud.getCopyStatus(),
        (status) => status.state === "up_to_date",
        abort,
        "the second version to be copied",
      )
      assert.equal(await readsBack(plan, 2), second)
      assert.ok(!cloud.copies.held.includes("secret plan"))
      assert.ok(!cloud.copies.held.includes("plan.md"))

      await owner.calls.cloud.disconnect()
      assert.equal(cloud.copies.revisionOf(plan), 0)
      assert.equal(cloud.copies.held, "")
    } finally {
      await cloud.close()
    }
  },
)
