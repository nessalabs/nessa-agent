import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import {
  ADDED_MODEL,
  addedModel,
  addedModelOverride,
  listedWhen,
  writeOverride,
} from "../../turns/pages/catalog-override.ts"
import { answerReviewCard, openChat } from "../../turns/pages/chat.ts"
import { sendFromDock } from "../../turns/turns.ts"
import { withModelProvider } from "../fake-model-probe.ts"
import { replyTurn, settleTurn, setupTeamWithMembers } from "../group-turns.ts"
import { newChat } from "../../src/client-steps.ts"

const UI_TIMEOUT_MS = 30_000

function statuses(parts: readonly { readonly text?: string }[] | undefined): number[] {
  const text = JSON.stringify(parts ?? [])
  return [...text.matchAll(/priced=(\d+)/g)].map((match) => Number(match[1]))
}

function pricedCall(save: string) {
  return [
    { do: "model", model: ADDED_MODEL, keepErrors: true, save },
    { do: "text", chunks: [`priced=\${${save}.status} `] },
  ]
}

export default story(
  {
    rule: "CATALOG-008",
    scenario: "egress-prices-follow-the-catalog",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    assert.ok(world.gateway)
    const namespace = world.gateway.namespace
    await withModelProvider(world, async (provider) => {
      const owner = await people.owner.app()
      const team = await setupTeamWithMembers({
        admin: owner,
        members: [people.owner],
        agent: agents.codex,
        name: `eval-prices-${seed}`,
        seed,
      })
      const owned = await owner.calls.account.listModelKeys({ groupId: team.groupId })
      await owner.calls.account.setModelKey(
        {
          revision: owned.revision,
          groupId: team.groupId,
          provider: "openai",
          apiKey: provider.key(`eval-prices-${seed}-team`),
        },
        { requestId: `eval-prices-${seed}-key` },
      )
      const channelName = `eval prices ${seed}`
      const channel = (
        await owner.calls.projects.create(
          {
            name: channelName,
            agent: agents.codex.kind,
            model: team.model,
            coordinator: false,
          },
          { requestId: `eval-prices-${seed}-channel` },
        )
      ).channel
      await owner.calls.organization.setOwner(
        { channelId: channel.channelId, to: team.owner, profileId: team.profileId },
        { requestId: `eval-prices-${seed}-transfer` },
      )
      const chat = randomUUID()
      await newChat(owner, {
        conversationId: chat,
        agent: agents.codex.kind,
        channelId: channel.channelId,
      })
      await owner.calls.sessions.setProfile({
        conversationId: chat,
        profileId: team.profileId,
      })
      await replyTurn({
        client: owner,
        agent: agents.codex,
        conversationId: chat,
        prompt: `prices open ${seed}`,
        reply: `prices ready ${seed}`,
        abort,
      })

      const window = await people.owner.window("chromium")
      try {
        const channelItem = window.page
          .locator(".workspace-sidebar")
          .getByText(channelName, { exact: true })
          .first()
        await channelItem.waitFor({ timeout: UI_TIMEOUT_MS })
        await channelItem.click()
        const dock = await openChat(window.page, chat)

        const turn = async (prompt: string, steps: readonly unknown[]) => {
          await agents.codex.queueTurn({ steps: [...steps, { do: "end" }] })
          await sendFromDock(owner, chat, dock, prompt)
        }
        const settled = async (prompt: string) => {
          assert.equal(await settleTurn(owner, chat, prompt, abort), "completed")
          const view = await owner.calls.sessions.get({ conversationId: chat })
          return statuses(view.messages.find((each) => each.userText === prompt)?.parts)
        }

        const before = `prices before the override ${seed}`
        await turn(before, pricedCall("before"))
        assert.deepEqual(
          await settled(before),
          [400],
          `${ADDED_MODEL} is not priced before the override adds it`,
        )

        writeOverride(namespace, addedModelOverride())
        await listedWhen(
          owner,
          (listed) => addedModel(listed) !== undefined,
          abort,
          `${ADDED_MODEL} listed`,
        )

        const across = `prices across the removal ${seed}`
        const reviewTitle = "Continue second priced call"
        const calls = provider.seen().length
        await turn(across, [
          ...pricedCall("first"),
          {
            do: "permission",
            title: reviewTitle,
            kind: "execute",
            rawInput: { command: "echo continue" },
            allow: [],
            deny: [],
          },
          ...pricedCall("second"),
        ])
        await waitFor(
          async () => {
            if (provider.seen().length <= calls) return undefined
            const current = await owner.calls.sessions.get({ conversationId: chat })
            return current.permissions[0]
          },
          (entry) => entry !== undefined,
          AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
          "the turn to pause on review after its first priced request",
        )
        writeOverride(namespace, {})
        await listedWhen(
          owner,
          (listed) => addedModel(listed) === undefined,
          abort,
          `${ADDED_MODEL} removed while the turn runs`,
        )
        const atRemoval = provider.seen().length
        const view = await owner.calls.sessions.get({ conversationId: chat })
        assert.deepEqual(
          statuses(view.messages.find((each) => each.userText === across)?.parts),
          [200],
          "the removal was seen before the turn's second request",
        )
        await answerReviewCard(owner, window.page, chat, "allow", abort, reviewTitle)
        assert.deepEqual(
          await settled(across),
          [200, 200],
          "the running turn stays priced with the table it started on",
        )
        assert.ok(
          provider.seen().length > atRemoval,
          "the second request reached the provider",
        )

        const after = `prices after the removal ${seed}`
        await turn(after, pricedCall("after"))
        assert.deepEqual(
          await settled(after),
          [400],
          "a turn that starts after the removal is priced without the model",
        )
      } finally {
        await window.close()
      }
    })
  },
)
