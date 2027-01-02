import assert from "node:assert/strict"
import { mkdirSync, writeFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { runTurn } from "../../desktop/artifacts.ts"
import { newChat } from "../../src/client-steps.ts"
import { gateway, mock, story } from "../../src/index.ts"

const LAST = "The last rule of the long skill."
const LONG = `---
name: review-changes
description: Reading a change before it is merged
---
${"Read every changed line twice.\n".repeat(6_000)}${LAST}
`

const AGENT = `---
name: Reviewer
description: Reads a change and looks for faults
color: green
skills: review-changes
---
Read the whole change first.
`

export default story(
  {
    rule: "DEFS-022",
    scenario: "what-is-on-the-computer-is-added-and-used",
    needs: ["world.local", "agent.mock", "agent.mock.claude", "fault.kill"],
    world: { gateway: gateway.local(), agents: { claude: mock.claude() } },
  },
  async ({ people, world, abort }) => {
    const served = world.gateway
    assert.ok(served !== undefined)
    const put = (path: string, text: string) => {
      const file = join(served.directory, "home", path)
      mkdirSync(dirname(file), { recursive: true })
      writeFileSync(file, text)
    }
    put(".agents/skills/review-changes/SKILL.md", LONG)
    put(".agents/skills/review-changes/notes/faults.md", "Look at the edges.\n")
    put(".claude/agents/reviewer.md", AGENT)

    const owner = await people.owner.app()
    const { items } = await owner.definitions.listFound({})
    assert.deepEqual(
      items.map(({ id, ready }) => [id, ready?.standing, ready?.needs]),
      [
        ["claude/agent/reviewer.md", "new", [{ name: "review-changes" }]],
        ["shared/skill/review-changes", "new", []],
      ],
    )
    const [reviewer, review] = items
    await assert.rejects(
      owner.definitions.addFound({ id: reviewer.id, name: "reviewer", ifLatest: 0 }),
      { code: "definition_skill_not_found" },
    )
    await owner.definitions.addFound({
      id: review.id,
      name: "review-changes",
      ifLatest: 0,
    })
    await owner.definitions.addFound({ id: reviewer.id, name: "reviewer", ifLatest: 0 })

    const { sessionId } = await newChat(owner, {
      startsWith: { agent: { name: "reviewer" } },
    })
    const load = (from: number) => ({
      do: "tool",
      title: "Load a skill",
      call: {
        server: "nessa-skills",
        tool: "load_skill",
        arguments: { name: "review-changes", from },
      },
    })
    const told = await runTurn(
      owner,
      world.agent("claude"),
      sessionId,
      "review this",
      [load(0), load(LONG.length - 9_000)],
      "${session.systemPrompt}",
      abort,
    )
    assert.match(told, /Read the whole change first\./)
    const chat = await owner.sessions.get({ sessionId })
    assert.ok(JSON.stringify(chat.tools ?? []).includes(LAST))

    put(".agents/skills/review-changes/SKILL.md", LONG.replace(LAST, "Changed."))
    const look = { color: "coral", picture: "book" }
    await owner.definitions.setLook({ kind: "skill", name: "review-changes", look })
    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")

    const after = await people.owner.app()
    const again = await after.definitions.listFound({})
    assert.deepEqual(
      again.items.map(({ id, ready }) => [id, ready?.standing, ready?.latest]),
      [
        ["claude/agent/reviewer.md", "same", 1],
        ["shared/skill/review-changes", "changed", 1],
      ],
    )
    await after.definitions.addFound({
      id: review.id,
      name: "review-changes",
      ifLatest: 1,
    })
    const [skill] = (await after.definitions.list({ kind: "skill" })).items
    assert.deepEqual([skill.latest, skill.inUse, skill.look], [2, 1, look])
  },
)
