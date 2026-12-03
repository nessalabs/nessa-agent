import { strict as assert } from "node:assert"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import { fileURLToPath } from "node:url"
import { DEMO, DEMO_KINDS } from "../../../../scripts/mcp-test-server/scenarios/demo.mjs"
import {
  DEMO_AGENTS,
  DEMO_SIZES,
  DemoRefusal,
  PASTE_EVERY,
  TURN_CAP,
  demoCounts,
  demoPlan,
  demoSpec,
} from "./demo-plan.mjs"

const root = fileURLToPath(new URL("../../../../", import.meta.url))

test("the turn cap is the SDK's retained-invocation limit", () => {
  const storage = readFileSync(
    join(root, "crates/nessa-sdk/src/application/agent_execution/sessions/storage.rs"),
    "utf8",
  )
  assert.match(storage, new RegExp(`pub const MAX_INVOCATIONS: usize = ${TURN_CAP};`))
})

const grid = []
for (const size of Object.keys(DEMO_SIZES))
  for (const seed of [0, 1, 7, 590, 0xffffffff])
    for (const agents of [["claude"], ["codex"], DEMO_AGENTS])
      grid.push({ size, seed, agents })

test("every size, seed and agent set gives one plan, the same each time, inside its numbers", () => {
  for (const asked of grid) {
    const spec = demoSpec(asked)
    const plan = demoPlan(spec)
    assert.deepEqual(demoPlan(demoSpec(asked)), plan)
    assert.equal(plan.projects.length, spec.projects)
    assert.equal(
      new Set(plan.projects.map((project) => project.name)).size,
      spec.projects,
    )
    const chats = [...plan.projects.flatMap((project) => project.chats), ...plan.loose]
    for (const project of plan.projects) {
      assert.ok(
        project.chats.length >= spec.chats[0] && project.chats.length <= spec.chats[1],
      )
      assert.ok(spec.agents.includes(project.agent))
    }
    assert.equal(plan.loose.length, spec.loose)
    const titles = chats.map((chat) => chat.title)
    if (plan.long) titles.push(plan.long.title)
    assert.equal(new Set(titles).size, titles.length, "titles are distinct")
    for (const chat of chats) {
      assert.ok(spec.agents.includes(chat.agent))
      assert.ok(chat.prompts.length >= 1 && chat.prompts.length <= spec.chatTurns)
    }
    const all = [...chats, ...(plan.long ? [plan.long] : [])]
    for (const chat of all) {
      const texts = chat.prompts.map((each) => each.text)
      assert.equal(new Set(texts).size, texts.length, `${chat.title} repeats a prompt`)
      for (const each of chat.prompts) {
        assert.ok(DEMO_KINDS.includes(each.kind))
        assert.ok(each.text.startsWith(DEMO[each.kind]))
        const others = DEMO_KINDS.filter((kind) => kind !== each.kind)
        assert.ok(
          others.every((kind) => !each.text.includes(DEMO[kind])),
          "a prompt names one kind",
        )
      }
    }
    assert.equal(plan.long?.prompts.length ?? 0, spec.longTurns)
    if (plan.long) {
      for (
        let start = 0;
        start + DEMO_KINDS.length <= spec.longTurns;
        start += DEMO_KINDS.length
      )
        assert.deepEqual(
          new Set(
            plan.long.prompts
              .slice(start, start + DEMO_KINDS.length)
              .map((each) => each.kind),
          ),
          new Set(DEMO_KINDS),
          "each run of kinds holds every kind once",
        )
      plan.long.prompts.forEach((each, index) =>
        assert.equal(each.text.includes("\n\nlog 0:"), (index + 1) % PASTE_EVERY === 0),
      )
    }
    const counts = demoCounts(plan)
    assert.equal(counts.projects, spec.projects)
    assert.equal(counts.chats, chats.length + (plan.long ? 1 : 0))
    assert.equal(
      counts.turns,
      all.reduce((sum, chat) => sum + chat.prompts.length, 0),
    )
  }
})

test("different seeds give different plans", () => {
  const plans = [1, 2, 3].map((seed) => JSON.stringify(demoPlan(demoSpec({ seed }))))
  assert.equal(new Set(plans).size, plans.length)
})

test("numbers outside their range, unknown names and agents are refused", () => {
  const refused = (asked, field) =>
    assert.throws(
      () => demoSpec(asked),
      (error) => error instanceof DemoRefusal && error.field === field,
    )
  refused({ size: "giant" }, "size")
  refused({ seed: -1 }, "seed")
  refused({ seed: 2 ** 32 }, "seed")
  refused({ seed: 1.5 }, "seed")
  refused({ agents: [] }, "agents")
  refused({ agents: ["claude", "claude"] }, "agents")
  refused({ agents: ["opencode"] }, "agents")
  refused({ longTurns: TURN_CAP + 1 }, "longTurns")
  refused({ longTurns: -1 }, "longTurns")
  refused({ projects: 65 }, "projects")
  refused({ chats: 201 }, "chats")
  refused({ chatTurns: 0 }, "chatTurns")
  refused({ loose: 1.5 }, "loose")
  refused({ widgets: 3 }, "widgets")
  assert.equal(demoSpec({ longTurns: TURN_CAP }).longTurns, TURN_CAP)
  assert.equal(demoPlan(demoSpec({ longTurns: 0 })).long, null)
  assert.deepEqual(demoSpec({ chats: 5 }).chats, [5, 5])
})
