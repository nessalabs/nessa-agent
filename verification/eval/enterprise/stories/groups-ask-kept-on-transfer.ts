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
import { settleTurn } from "../group-turns.ts"

const ASK_ARGS = {
  question: "Move this chat to the team?",
  choices: [
    { label: "Keep decision", consequence: "The question stays with its asker." },
    { label: "Defer", consequence: "Decide after moving." },
  ],
  recommended: 0,
  reason: "Ownership transfer preserves who a question was asked of.",
}

export default story(
  {
    rule: "GROUP-008",
    scenario: "ask-stays-with-asker-after-transfer",
    needs: ["world.local", "people.many", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: {
        owner: person({ role: "owner" }),
        bea: person(),
        carl: person(),
      },
      agents: { codex: mock.codex() },
    },
  },
  async ({ people, agents, seed, abort }) => {
    const owner = await people.owner.client()
    const bea = await people.bea.client()
    const carl = await people.carl.client()

    const before = await owner.groups.list()
    const root = before.groups.find((each) => each.parentId === null)
    assert.ok(root, "the organization has a root group")
    assert.ok(people.bea.membershipId && people.carl.membershipId)
    const team = await owner.groups.create(before.revision, root.id, `ask-move-${seed}`)
    const afterBea = await owner.groups.addMember(
      team.revision,
      team.groupId,
      people.bea.membershipId,
    )
    await owner.groups.addMember(
      afterBea.revision,
      team.groupId,
      people.carl.membershipId,
    )

    const conversationId = randomUUID()
    await carl.conversation.create({
      conversationId,
      agent: agents.codex.kind,
    })
    const asking = `own ask before transfer ${seed}`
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
    await carl.conversation.submit(carl.conversation.prepare(conversationId, asking))
    assert.equal(await settleTurn(carl, conversationId, asking, abort), "completed")

    const rowOf = async (client: PersonClient) =>
      (await client.conversation.list({})).conversations.find(
        (each) => each.conversationId === conversationId,
      )

    const ownAsk = await waitFor(
      async () => (await rowOf(carl))?.ask,
      (found) => found !== undefined,
      AbortSignal.any([abort, AbortSignal.timeout(15_000)]),
      "carl's own chat row to carry the ask",
    )
    assert.ok(ownAsk, "a question in the person's own chat is on their row")

    await carl.channels.transfer({
      requestId: `${conversationId}-to-group`,
      conversationId,
      to: { kind: "group", id: team.groupId },
    })

    assert.equal(
      (await rowOf(carl))?.ask?.askId,
      ownAsk.askId,
      "the question stays with its asker after moving the chat to the group",
    )
    assert.equal(
      (await carl.conversation.decisions(conversationId)).decisions.length,
      1,
      "the asker still lists their decision after the chat moved",
    )
    const beaRow = await rowOf(bea)
    assert.ok(beaRow, "the other group member lists the chat given to the group")
    assert.equal(
      beaRow.ask,
      undefined,
      "the other group member is not shown the moved chat's question",
    )
  },
)
