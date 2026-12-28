import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  gateway,
  mock,
  person,
  story,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { withOpenAiProbe } from "../fake-model-probe.ts"
import { replyTurn, settleTurn, setupTeamWithMembers } from "../group-turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const ASK_ARGS = {
  question: "Ship the team release today?",
  choices: [
    { label: "Ship now", consequence: "The release goes out this afternoon." },
    { label: "Wait", consequence: "The release waits for Monday." },
  ],
  recommended: 0,
  reason: "All checks passed on the branch.",
}

async function walkedIds(client: PersonClient): Promise<Set<string>> {
  const ids = new Set<string>()
  let cursor: Awaited<ReturnType<PersonClient["sessions"]["listAll"]>>["next"] | undefined
  for (let page = 0; page < 50; page += 1) {
    const observed = await client.sessions.listAll(
      cursor === undefined ? {} : { after: cursor },
    )
    for (const row of observed.items) ids.add(row.sessionId)
    if (observed.complete || !observed.next) break
    cursor = observed.next
  }
  return ids
}

export default story(
  {
    rule: "GROUP-008",
    scenario: "ask-belongs-to-turn-initiator",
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
        name: "ask",
        seed,
      })

      const channel = (
        await bea.projects.create(
          {
            name: `ask-${seed}`,
            agent: agents.codex.kind,
            model: team.model,
            coordinator: false,
            owner: team.owner,
          },
          { requestId: `ask-channel-${seed}` },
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

      const asking = `ask owner in group ${seed}`
      await agents.codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "ask_owner",
            call: {
              server: "nessa-agents",
              tool: "ask_owner",
              arguments: ASK_ARGS,
            },
            save: "asked",
          },
          { do: "text", chunks: ["asked ", "${asked.askId}"] },
          { do: "end" },
        ],
      })
      await sendText(carl, conversationId, asking)
      assert.equal(await settleTurn(carl, conversationId, asking, abort), "completed")

      const rowOf = async (client: PersonClient) =>
        (await client.sessions.list()).items.find(
          (each) => each.sessionId === conversationId,
        )

      const asked = await waitFor(
        async () => (await rowOf(carl))?.ask,
        (found) => found !== undefined,
        AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
        "carl's row to carry the ask",
      )
      assert.ok(asked, "the person whose turn asked sees the ask on their row")
      assert.equal(
        asked.askedOf,
        people.carl.principalId,
        "the ask names the person whose turn asked it",
      )
      assert.ok(
        (await walkedIds(carl)).has(conversationId),
        "walking the catalogue page by page reaches the group's conversation",
      )

      const beaRow = await rowOf(bea)
      assert.ok(beaRow, "the other person in the group lists the conversation")
      assert.equal(beaRow.ask, undefined, "the other person in the group sees no ask")

      const carlDecisions = await carl.sessions.listDecisions({
        sessionId: conversationId,
      })
      assert.ok(
        carlDecisions.items.some((each) => each.ask.askId === asked.askId),
        "the asker's decisions list the ask",
      )
      const beaDecisions = await bea.sessions.listDecisions({ sessionId: conversationId })
      assert.equal(
        beaDecisions.items.length,
        0,
        "the other person in the group lists no decision",
      )

      assert.equal(
        (
          await bea.sessions.setDecisionAutoPick({
            sessionId: conversationId,
            askId: asked.askId,
            paused: true,
          })
        ).applied,
        false,
        "the other person in the group cannot pause the asker's auto-pick",
      )

      await replyTurn({
        client: bea,
        agent: agents.codex,
        conversationId,
        prompt: `group aside ${seed}`,
        reply: `aside answered ${seed}`,
        abort,
      })

      const still = (await rowOf(carl))?.ask
      assert.equal(
        still?.askId,
        asked.askId,
        "the other person's message leaves the asker's decision waiting",
      )
    })
  },
)
