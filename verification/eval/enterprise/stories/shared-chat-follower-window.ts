import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { join } from "node:path"
import {
  gateway,
  mock,
  person,
  story,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { gatewayExecutable } from "../../src/gateway-env.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { startPersonalGateway, writeNativeConfig } from "../guest-topology.ts"

const SYNC_TIMEOUT_MS = 45_000
const UI_TIMEOUT_MS = 30_000

function samePeerKey(
  left: readonly number[] | undefined,
  right: readonly number[],
): boolean {
  return (
    left !== undefined &&
    left.length === right.length &&
    left.every((byte, index) => byte === right[index])
  )
}

async function grantSharedChat(
  follower: PersonClient,
  grantor: PersonClient,
  grantorAddress: string,
  conversationId: string,
  abort: AbortSignal,
): Promise<{ readonly peerKey: number[]; readonly credentialId: string }> {
  const created = await grantor.pairing.create({ enrollee: "gateway" })
  const joined = await follower.peer.enroll({
    address: grantorAddress,
    code: created.code,
  })
  const peerKey = [...joined.peerKey]
  const claimed = await waitFor(
    async () =>
      (await grantor.pairing.status(created.status.invitationId)).claimedDeviceKey ??
      null,
    (key) => key !== null,
    AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
    "follower to claim grantor invitation",
  )
  assert.ok(claimed)
  const approved = await grantor.pairing.approve(created.status.invitationId, claimed)
  assert.equal(approved.activationStopped, undefined)

  const peer = await waitFor(
    async () => {
      const found = (await follower.peer.list()).items.find((item) =>
        samePeerKey(item.peerKey, peerKey),
      )
      return found?.phase === "active" && found.credentialId ? found : null
    },
    (found) => found !== null,
    AbortSignal.any([abort, AbortSignal.timeout(SYNC_TIMEOUT_MS)]),
    "follower peer enrollment to become active",
  )
  assert.ok(peer?.credentialId)

  await grantor.conversation.share(conversationId, peer.credentialId, ["read"])
  await follower.peer.follow({
    peerKey: peer.peerKey,
    conversations: [conversationId],
    keepBytes: 268_435_456,
  })
  await waitFor(
    async () => {
      const { conversations } = await follower.conversation.list({})
      return conversations.some((row) => row.conversationId === conversationId)
    },
    (listed) => listed,
    AbortSignal.any([abort, AbortSignal.timeout(SYNC_TIMEOUT_MS)]),
    "granted chat to join follower conversation list",
  )
  return { peerKey, credentialId: peer.credentialId }
}

export default story(
  {
    rule: "SHARE-008",
    scenario: "shared-chat-follower-window",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    assert.ok(world.gateway, "world has a gateway")
    writeNativeConfig(world.gateway.namespace, "127.0.0.1:0")
    await world.server.restart()
    const gatewayBin = gatewayExecutable(undefined, process.env, repoRoot)
    const follower = await people.owner.app()
    const grantor = await startPersonalGateway(
      {
        executable: gatewayBin,
        instance: `eval-shared-chat-grantor-${seed}`,
        configPath: world.gateway
          ? join(world.gateway.namespace, "config.json")
          : undefined,
      },
      abort,
    )
    let peerKey: number[] | undefined
    try {
      const chatId = randomUUID()
      const title = `Shared chat ${seed}`
      await grantor.client.conversation.create({
        conversationId: chatId,
        agent: agents.codex.kind,
      })
      await agents.codex.queueTurn({
        steps: [{ do: "text", chunks: [`grantor reply ${seed}`] }, { do: "end" }],
      })
      await grantor.client.conversation.submit(
        grantor.client.conversation.prepare(chatId, "hello from the grantor"),
      )
      await waitFor(
        async () =>
          (await grantor.client.conversation.list({})).conversations.some(
            (each) => each.conversationId === chatId && Boolean(each.title),
          ),
        (listed) => listed,
        AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
        "granted chat to be listed on grantor",
      )
      await grantor.client.conversation.rename(chatId, title)
      await waitFor(
        async () =>
          (await grantor.client.conversation.list({})).conversations.some(
            (each) => each.conversationId === chatId && each.title === title,
          ),
        (named) => named,
        AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
        "grantor to keep renamed shared chat title",
      )

      const granted = await grantSharedChat(
        follower,
        grantor.client,
        grantor.listenAddress,
        chatId,
        abort,
      )
      peerKey = granted.peerKey

      const window = await people.owner.window()
      try {
        const page = window.page
        const workspace = page.locator("[data-workspace]")
        if (
          (await workspace.count()) > 0 &&
          (await workspace.getAttribute("data-list")) !== "open"
        ) {
          await page.keyboard.press("ControlOrMeta+Alt+KeyS")
        }

        const row = page.locator(`[data-session-row="${chatId}"]`, { hasText: title })
        await row.first().waitFor({ state: "visible", timeout: 60_000 })
        await row.first().click()

        const transcript = page.locator(".workspace-transcript")
        await waitFor(
          async () =>
            (await transcript.count()) === 1 &&
            (await transcript.innerText()).includes("hello from the grantor"),
          (copied) => copied,
          AbortSignal.any([abort, AbortSignal.timeout(UI_TIMEOUT_MS)]),
          "granted chat transcript to show grantor message",
        )

        const saidOf = (view: {
          readonly messages: readonly { readonly userText?: string }[]
        }) =>
          view.messages
            .map((msg) => msg.userText)
            .filter((text): text is string => Boolean(text))

        const followerSaid = saidOf(await follower.conversation.read(chatId))
        const grantorSaid = saidOf(await grantor.client.conversation.read(chatId))
        assert.ok(followerSaid.includes("hello from the grantor"))
        assert.deepEqual(followerSaid, grantorSaid.slice(0, followerSaid.length))

        await waitFor(
          async () => {
            const peer = (await follower.peer.list()).items.find((item) =>
              samePeerKey(item.peerKey, peerKey!),
            )
            return peer?.sync?.state === "synced" && peer.sync.conversations === 1
          },
          (synced) => synced,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "follower to finish initial shared chat sync",
        )

        const marker = `Grantor follow-up ${randomUUID()}`
        await agents.codex.queueTurn({
          steps: [{ do: "text", chunks: [`follow-up reply ${seed}`] }, { do: "end" }],
        })
        await grantor.client.conversation.submit(
          grantor.client.conversation.prepare(chatId, marker),
        )
        await waitFor(
          async () => {
            const view = await follower.conversation.read(chatId)
            return saidOf(view).filter((text) => text === marker).length === 1
          },
          (saved) => saved,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "retained cache to apply grantor follow-up",
        )
        const paneMarker = transcript.getByText(marker, { exact: true })
        await waitFor(
          async () => (await paneMarker.count()) === 1 && (await paneMarker.isVisible()),
          (painted) => painted,
          AbortSignal.any([abort, AbortSignal.timeout(10_000)]),
          "follow-up to appear in open follower pane",
        )

        const note = `follower note ${seed}`
        const dock = page.locator("[data-pane-key][data-pane-focused] .workspace-dock")
        await dock.locator("[data-composer-field]").fill(note)
        await dock.getByRole("button", { name: "Send", exact: true }).click()

        const refusal = await waitFor(
          async () => {
            const banner = page.locator("[data-send-failure], [data-unsent]")
            if ((await banner.count()) < 1) return null
            return banner.first().innerText()
          },
          (text) => text !== null,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "follower compose attempt to be refused",
        )
        assert.ok(refusal)
        assert.ok(
          refusal.includes("capabilities_refused") || /couldn.t send/i.test(refusal),
          `follower refusal reads ${JSON.stringify(refusal)}`,
        )

        const grantorAfter = await grantor.client.conversation.read(chatId)
        assert.equal(
          JSON.stringify(grantorAfter).includes(note),
          false,
          "follower note was never written on grantor",
        )

        await grantor.client.conversation.unshare(chatId, granted.credentialId)
        await waitFor(
          async () =>
            (await page.locator(`[data-session-row="${chatId}"]`).count()) === 0,
          (gone) => gone,
          AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
          "unshare to remove granted chat row from follower window",
        )
      } finally {
        await window.close()
      }
    } finally {
      if (peerKey) await follower.peer.forget({ peerKey }).catch(() => {})
      await grantor.close()
    }
  },
)
