import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, nessaClient, person, story, waitFor } from "../../src/index.ts"
import {
  ADDED_MODEL,
  addedModel,
  addedModelOverride,
  listedWhen,
  writeOverride,
} from "../../turns/pages/catalog-override.ts"
import { withModelProvider } from "../fake-model-probe.ts"
import { replyTurn, settleTurn, setupTeamWithMembers } from "../group-turns.ts"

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
    needs: ["world.local", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    assert.ok(world.gateway)
    const namespace = world.gateway.namespace
    const { permissionTargets } = await nessaClient()
    await withModelProvider(world, async (provider) => {
      const owner = await people.owner.app()
      const team = await setupTeamWithMembers({
        admin: owner,
        members: [people.owner],
        agent: agents.codex,
        name: `eval-prices-${seed}`,
        seed,
      })
      const owned = await owner.modelAccounts.get(team.groupId)
      await owner.modelAccounts.setKey(
        `eval-prices-${seed}-key`,
        owned.revision,
        team.groupId,
        "openai",
        provider.key(`eval-prices-${seed}-team`),
      )
      const channel = await owner.channels.create({
        requestId: `eval-prices-${seed}-channel`,
        name: `eval prices ${seed}`,
        agent: agents.codex.kind,
        model: team.model,
        coordinator: false,
      })
      await owner.channels.transfer({
        requestId: `eval-prices-${seed}-transfer`,
        channelId: channel.channelId,
        to: team.owner,
        profileId: team.profileId,
      })
      const chat = randomUUID()
      await owner.conversation.create({
        conversationId: chat,
        agent: agents.codex.kind,
        channelId: channel.channelId,
      })
      await owner.team.setProfile(chat, team.profileId)
      await replyTurn({
        client: owner,
        agent: agents.codex,
        conversationId: chat,
        prompt: `prices open ${seed}`,
        reply: `prices ready ${seed}`,
        abort,
      })

      const turn = async (prompt: string, steps: readonly unknown[]) => {
        await agents.codex.queueTurn({ steps: [...steps, { do: "end" }] })
        await owner.conversation.submit(owner.conversation.prepare(chat, prompt))
      }
      const settled = async (prompt: string) => {
        assert.equal(await settleTurn(owner, chat, prompt, abort), "completed")
        const view = await owner.conversation.read(chat)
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
      const calls = provider.seen().length
      await turn(across, [
        ...pricedCall("first"),
        {
          do: "permission",
          title: "Continue second priced call",
          kind: "execute",
          rawInput: { command: "echo continue" },
          allow: [],
          deny: [],
        },
        ...pricedCall("second"),
      ])
      const waitingReview = await waitFor(
        async () => {
          if (provider.seen().length <= calls) return undefined
          const current = await owner.conversation.read(chat)
          return current.permissions[0]
        },
        (entry) => entry !== undefined,
        AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
        "the turn to pause on review after its first priced request",
      )
      assert.ok(waitingReview)
      writeOverride(namespace, {})
      await listedWhen(
        owner,
        (listed) => addedModel(listed) === undefined,
        abort,
        `${ADDED_MODEL} removed while the turn runs`,
      )
      const atRemoval = provider.seen().length
      const view = await owner.conversation.read(chat)
      assert.deepEqual(
        statuses(view.messages.find((each) => each.userText === across)?.parts),
        [200],
        "the removal was seen before the turn's second request",
      )
      const detail = await owner.conversation.permissionReview(chat, waitingReview.review)
      const allowOption = detail.options.find((each) => each.effect === "allow")
      assert.ok(allowOption, "review offers an allow option")
      const [target] = permissionTargets({
        conversationId: chat,
        permissions: [
          {
            review: waitingReview.review,
            executionId: detail.executionId,
            permissionId: detail.permissionId,
            options: detail.options,
          },
        ],
      })
      assert.ok(target, "review resolves a permission target")
      await owner.conversation.answer(target, allowOption.id)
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
    })
  },
)
