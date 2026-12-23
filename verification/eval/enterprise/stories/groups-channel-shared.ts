import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, person, story } from "../../src/index.ts"
import { withOpenAiProbe } from "../fake-model-probe.ts"
import { refusalCode, replyTurn, setupTeamWithMembers } from "../group-turns.ts"
import { everyProject, newChat } from "../../src/client-steps.ts"

export default story(
  {
    rule: "GROUP-006",
    scenario: "members-share-channel-and-board",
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
        name: "shared",
        seed,
      })

      const channel = (
        await bea.calls.projects.create(
          {
            name: `shared-${seed}`,
            agent: agents.codex.kind,
            model: team.model,
            coordinator: false,
            owner: team.owner,
          },
          { requestId: `shared-channel-${seed}` },
        )
      ).channel
      assert.deepEqual(channel.owner, team.owner)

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
        prompt: `first member hello ${seed}`,
        reply: `answered first ${seed}`,
        abort,
      })

      const carlChannels = await everyProject(carl)
      assert.ok(
        carlChannels.channels.some((each) => each.channelId === channel.channelId),
        "the second person in the group lists the group's channel",
      )
      const carlConversations = await carl.calls.sessions.list()
      assert.ok(
        carlConversations.conversations.some(
          (each) => each.conversationId === conversationId,
        ),
        "the second person in the group lists the group's conversation",
      )

      await replyTurn({
        client: carl,
        agent: agents.codex,
        conversationId,
        prompt: `second member follow-up ${seed}`,
        reply: `answered second ${seed}`,
        abort,
      })

      const onPersonalBoard = await refusalCode(
        carl.calls.issues
          .create({ projectId: channel.channelId, title: `personal-board-${seed}` })
          .then(({ issue }) => issue),
      )
      assert.equal(
        onPersonalBoard,
        "issue_not_permitted",
        "filing a group channel's issue on a member's own board is refused",
      )

      const onGroupBoard = await refusalCode(
        carl.calls.issues
          .create({
            projectId: channel.channelId,
            title: `group-board-${seed}`,
            owner: team.owner,
          })
          .then(({ issue }) => issue),
      )
      assert.equal(
        onGroupBoard,
        "allowed",
        "filing a group channel's issue on the group's board succeeds",
      )

      const adminConversations = await admin.calls.sessions.list()
      assert.ok(
        !adminConversations.conversations.some(
          (each) => each.conversationId === conversationId,
        ),
        "an admin outside the group does not list the group's conversation",
      )
      const adminChannels = await everyProject(admin)
      assert.ok(
        !adminChannels.channels.some((each) => each.channelId === channel.channelId),
        "an admin outside the group does not list the group's channel",
      )
    })
  },
)
