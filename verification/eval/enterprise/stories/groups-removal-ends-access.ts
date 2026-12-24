import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { withOpenAiProbe } from "../fake-model-probe.ts"
import { refusalCode, replyTurn, setupTeamWithMembers } from "../group-turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

export default story(
  {
    rule: "GROUP-007",
    scenario: "removed-member-loses-live-access",
    needs: ["world.hosted", "people.many", "agent.mock"],
    world: {
      gateway: gateway.hosted(),
      people: {
        owner: person({ role: "owner" }),
        ada: person({ role: "admin" }),
        bea: person(),
        carl: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    await withOpenAiProbe(world, async () => {
      const admin = await people.ada.client()
      const bea = await people.bea.client()
      const carl = await people.carl.client()
      const team = await setupTeamWithMembers({
        admin,
        members: [people.bea, people.carl],
        agent: agents.codex,
        name: "removal",
        seed,
      })

      const channel = (
        await bea.calls.projects.create(
          {
            name: `removal-${seed}`,
            agent: agents.codex.kind,
            model: team.model,
            coordinator: false,
            owner: team.owner,
          },
          { requestId: `removal-channel-${seed}` },
        )
      ).channel
      const conversationId = randomUUID()
      await newChat(bea, {
        conversationId,
        agent: agents.codex.kind,
        channelId: channel.channelId,
      })
      await bea.calls.sessions.setProfile({ conversationId, profileId: team.profileId })

      await replyTurn({
        client: bea,
        agent: agents.codex,
        conversationId,
        prompt: `removal opening ${seed}`,
        reply: `removal opened ${seed}`,
        abort,
      })

      let latestIds: readonly string[] | undefined
      let viewEnded = false
      const following: { close(): Promise<void> }[] = []
      const stop = new AbortController()
      const { signal } = stop
      const followList = async () => {
        const { heldConversationList } = await import("@nessa/client/internal")
        const held = heldConversationList()
        for await (const step of carl.conversationList.follow({}, { signal })) {
          held.take(step)
          latestIds = held.rows().map((each) => each.conversationId)
        }
      }
      try {
        void followList()
        following.push(
          await carl.subscriptions.view(conversationId, {
            view: () => {},
            ended: () => {
              viewEnded = true
            },
          }),
        )

        await waitFor(
          async () => latestIds?.includes(conversationId) ?? false,
          (present) => present,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "carl's list subscription to show the group's conversation",
        )

        assert.ok(people.carl.membershipId, "carl has a membership id")
        const current = await admin.calls.organization.listGroups()
        await admin.calls.organization.removeGroupMember({
          revision: current.revision,
          groupId: team.groupId,
          membershipId: people.carl.membershipId,
        })

        await replyTurn({
          client: bea,
          agent: agents.codex,
          conversationId,
          prompt: `removal after ${seed}`,
          reply: `still answering bea ${seed}`,
          abort,
        })

        await waitFor(
          async () => latestIds !== undefined && !latestIds.includes(conversationId),
          (dropped) => dropped,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "carl's list subscription to drop the group's conversation",
        )
        await waitFor(
          async () => viewEnded,
          (ended) => ended,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "carl's view subscription to end",
        )

        const sent = await refusalCode(
          sendText(carl, conversationId, `removal refused ${seed}`),
        )
        assert.notEqual(
          sent,
          "allowed",
          "a person taken out of the group cannot send a message in its conversation",
        )
      } finally {
        stop.abort()
        for (const sub of following) await sub.close().catch(() => {})
      }
    })
  },
)
