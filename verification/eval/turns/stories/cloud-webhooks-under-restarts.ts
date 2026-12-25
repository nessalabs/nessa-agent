import assert from "node:assert/strict"
import { seededRandom } from "../../src/chaos.ts"
import { newChat, sendText } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { settled } from "../../desktop/conversations.ts"
import {
  PretendWebhookInbox,
  signedGithubWebhook,
} from "../../desktop/pretend-webhook-inbox.ts"
import { walkThroughSignIn } from "../../desktop/sign-in-answer.ts"
import { cloudUser, startStandInCloud } from "../../desktop/stand-in-cloud.ts"
import { realTimer } from "../../src/time.ts"

const PASSPHRASE = "eval cloud webhooks vault passphrase"
const ADDRESSES = 3
const ROUNDS = 5
const LENGTHS = [3, 40_000, 200, 9_000]

export default story(
  {
    rule: "NCHOOK-004",
    scenario: "a-gateway-that-is-killed-again-and-again",
    needs: ["world.local", "agent.mock", "fault.kill"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort, seed }) => {
    const random = seededRandom(seed)
    const now = () => realTimer().wallNow!()
    const inbox: PretendWebhookInbox = new PretendWebhookInbox(
      cloudUser,
      () => cloud.devices.newestDevice,
      now,
    )
    const cloud = await startStandInCloud({
      routes: (asked, req, res) => inbox.answers(asked, req, res),
      sockets: (asked, req, socket, head) => inbox.connects(asked, req, socket, head),
    })
    const config = cloud.writeConfig(world.server.directory)
    try {
      await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
      let owner = await people.owner.client()
      await owner.account.createVault({ passphrase: PASSPHRASE })
      const { signIn } = await owner.cloud.signIn()
      assert.ok(signIn?.url !== undefined)
      await walkThroughSignIn(signIn.url)
      await waitFor(
        () => owner.cloud.getStatus(),
        (status) => status.state === "connected",
        abort,
        "the pretend Nessa Cloud to be connected",
      )

      const chats = []
      for (let at = 0; at < ADDRESSES; at += 1) {
        const { sessionId: conversationId } = await newChat(owner, { agent: "codex" })
        await sendText(owner, conversationId, "Hello")
        assert.equal(await settled(owner, conversationId, "Hello", abort), "completed")
        const { hook, signingSecret } = await owner.cloud.createWebhook({
          label: `Chat ${at}`,
          provider: "github",
          sessionId: conversationId,
        })
        assert.ok(signingSecret !== undefined)
        chats.push({ sessionId: conversationId, url: hook.url, signingSecret })
      }

      const sent = new Map<string, string>()
      let last = 0
      for (let round = 0; round < ROUNDS; round += 1) {
        for (const { sessionId: conversationId, url, signingSecret } of chats) {
          const title = `webhook-${round}-of-${conversationId}-ends`
          const filler = "x".repeat(random.pick(LENGTHS))
          last = inbox.receives(url, signedGithubWebhook(signingSecret, title, filler))
          sent.set(title, conversationId)
        }
        await realTimer().sleep(random.int(400), abort)
        await world.faults.kill("gateway", "SIGKILL")
        await world.faults.restart("gateway")
        owner = await people.owner.client()
        await owner.account.unlockVault({ passphrase: PASSPHRASE })
      }
      await waitFor(
        () => inbox.confirmed.at(-1),
        (through) => through === last,
        abort,
        "every webhook to be saved and confirmed",
      )

      const { items } = await owner.cloud.listWebhookDeadLetters()
      const setAside = items.reduce((sum, { count }) => sum + count, 0)
      let started = 0
      for (const { sessionId: conversationId } of chats) {
        const { messages } = await owner.sessions.get({ sessionId: conversationId })
        const firstTries = messages.filter(({ resumedFrom }) => resumedFrom === undefined)
        for (const [title, chat] of sent) {
          const found = firstTries.filter(({ userText }) => userText.includes(title))
          assert.ok(found.length <= (chat === conversationId ? 1 : 0), title)
          started += found.length
        }
      }
      assert.ok(
        started + setAside >= sent.size,
        `${started} started and ${setAside} set aside of ${sent.size}`,
      )
      for (const { reason } of items) assert.equal(reason, "turn_unconfirmed")
      assert.ok(started >= sent.size - ROUNDS, `only ${started} started`)
    } finally {
      inbox.close()
      await cloud.close()
    }
  },
)
