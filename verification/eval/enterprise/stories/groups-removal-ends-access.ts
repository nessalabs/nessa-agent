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
        await bea.projects.create(
          {
            name: `removal-${seed}`,
            agent: agents.codex.kind,
            model: team.model,
            coordinator: false,
            owner: team.owner,
          },
          { requestId: `removal-channel-${seed}` },
        )
      ).project
      const conversationId = randomUUID()
      await newChat(bea, {
        sessionId: conversationId,
        agent: agents.codex.kind,
        projectId: channel.projectId,
      })
      await bea.sessions.setProfile({
        sessionId: conversationId,
        profileId: team.profileId,
      })

      await replyTurn({
        client: bea,
        agent: agents.codex,
        conversationId,
        prompt: `removal opening ${seed}`,
        reply: `removal opened ${seed}`,
        abort,
      })

      let latestIds: readonly string[] | undefined
      let viewed = 0
      let viewEnd: unknown
      const stop = new AbortController()
      const { signal } = stop
      const followList = async () => {
        const { heldConversationList } = await import("@nessa/client/internal")
        const held = heldConversationList()
        for await (const step of carl.sessions.followList({}, { signal })) {
          held.take(step)
          latestIds = held.rows().map((each) => each.sessionId)
        }
      }
      try {
        const followView = async () => {
          for await (const step of carl.sessions.followView(conversationId, {
            signal,
          }))
            viewed += step.changes.length
        }
        void followList()
        void followView().catch((error: unknown) => {
          viewEnd = error
        })

        await waitFor(
          async () => latestIds?.includes(conversationId) ?? false,
          (present) => present,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "carl's list subscription to show the group's conversation",
        )

        await waitFor(
          async () => viewed,
          (views) => views > 0,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "carl to be told the conversation's view",
        )
        assert.equal(viewEnd, undefined, "carl follows until the removal")

        assert.ok(people.carl.membershipId, "carl has a membership id")
        const current = await admin.organization.listGroups()
        await admin.organization.removeGroupMember({
          ifRevision: current.revision,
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
          async () => viewEnd,
          (end) => end !== undefined,
          AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
          "carl's follow of the view to end",
        )
        assert.equal(await refusalCode(Promise.reject(viewEnd)), "session_not_found")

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
      }
    })
  },
)
