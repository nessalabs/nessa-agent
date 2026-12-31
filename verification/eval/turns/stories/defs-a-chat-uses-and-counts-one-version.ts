import assert from "node:assert/strict"
import { runTurn } from "../../desktop/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"
import { gateway, mock, story, waitFor } from "../../src/index.ts"

const skill = (says: string) => [
  {
    path: "SKILL.md",
    text: `---\nname: review-changes\ndescription: Reading a change before it is merged\n---\n${says}\n`,
  },
]

const AGENT = `---
name: reviewer
description: Reads a change and looks for faults
agent: claude
skills:
  - review-changes
---
Read the whole change first.
`

export default story(
  {
    rule: "DEFS-012",
    scenario: "a-chat-uses-and-counts-one-version",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "fault.kill"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ people, world, abort }) => {
    const owner = await people.owner.app()
    const review = { kind: "skill", name: "review-changes" } as const
    const reviewer = { kind: "agent", name: "reviewer" } as const
    await owner.definitions.save({ ...review, files: skill("First way."), ifLatest: 0 })
    await owner.definitions.save({ ...review, files: skill("Second way."), ifLatest: 1 })
    await owner.definitions.save({
      ...reviewer,
      files: [{ path: "AGENT.md", text: AGENT }],
      ifLatest: 0,
    })

    await assert.rejects(
      newChat(owner, { startsWith: { skills: [{ name: "nothing" }] } }),
      {
        code: "definition_not_found",
      },
    )
    const { sessionId } = await newChat(owner, {
      startsWith: { agent: { name: "reviewer" } },
    })
    await owner.definitions.setInUse({ ...review, version: 2, ifInUse: 1 })
    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")

    const after = await people.owner.app()
    const load = (path?: string) => ({
      do: "tool",
      title: "Load a skill",
      call: {
        server: "nessa-skills",
        tool: "load_skill",
        arguments: { name: "review-changes", path },
      },
    })
    const told = await runTurn(
      after,
      world.agent("claude"),
      sessionId,
      "review this",
      [load(), load("SKILL.md")],
      "${session.systemPrompt}",
      abort,
    )
    assert.match(told, /Read the whole change first\./)
    assert.match(told, /- review-changes: Reading a change before it is merged/)
    const chat = await after.sessions.get({ sessionId })
    const loaded = JSON.stringify(chat.tools ?? [])
    assert.match(loaded, /First way\./, "the chat keeps its version")
    assert.doesNotMatch(loaded, /Second way\./)

    const { items } = await waitFor(
      () => after.definitions.listNumbers(review),
      (page) => page.items.length > 0,
      abort,
      "the turn to be counted",
    )
    assert.equal(items.length, 1, "version 2 ran in no chat")
    const { version, turns, finished, turnsLoaded, toolCalls } = items[0]
    assert.deepEqual(
      { version, turns, finished, turnsLoaded, toolCalls },
      { version: 1, turns: 1, finished: 1, turnsLoaded: 1, toolCalls: 2 },
    )
    const [read] = (await after.definitions.listTurns(review)).items
    assert.equal(read.loads, 2, "asking for SKILL.md by its path counts as well")
    const [turn] = (await after.definitions.listTurns(reviewer)).items
    assert.deepEqual([turn.sessionId, turn.outcome], [sessionId, "finished"])

    const plain = await newChat(after, { agent: "claude" })
    const bare = await runTurn(
      after,
      world.agent("claude"),
      plain.sessionId,
      "what were you told",
      [],
      "${session.systemPrompt}",
      abort,
    )
    assert.doesNotMatch(bare, /load_skill/)
    assert.equal((await after.definitions.listTurns(reviewer)).items.length, 1)
  },
)
