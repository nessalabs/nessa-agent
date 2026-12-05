import { strict as assert } from "node:assert"
import { test } from "node:test"
import { DEMO, DEMO_KINDS } from "../../../../scripts/mcp-test-server/scenarios/demo.mjs"
import {
  DEMO_AGENTS,
  DEMO_SIZES,
  DemoRefusal,
  PASTE_EVERY,
  demoCounts,
  demoPlan,
  demoSpec,
} from "./demo-plan.mjs"

test("the long chat has no turn limit: the huge demo runs past a thousand turns", () => {
  assert.ok(DEMO_SIZES.huge.longTurns > 1024)
  assert.equal(demoSpec({ size: "huge" }).longTurns, DEMO_SIZES.huge.longTurns)
  assert.equal(demoSpec({ longTurns: 100000 }).longTurns, 100000)
  assert.equal(
    demoPlan(demoSpec({ size: "small", longTurns: 1025 })).long.prompts.length,
    1025,
  )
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
      assert.ok(
        project.tasks.length >= spec.tasks[0] && project.tasks.length <= spec.tasks[1],
      )
      const named = project.tasks.flatMap((task) => [
        task.title,
        ...task.subs.map((sub) => sub.title),
      ])
      assert.equal(new Set(named).size, named.length, "task titles are distinct")
      for (const task of project.tasks) {
        assert.ok(["todo", "backlog", "done", "canceled"].includes(task.state))
        assert.ok(task.subs.length <= 3)
        if (task.state === "done" || task.state === "canceled")
          assert.ok(
            task.subs.every((sub) => sub.state === "done"),
            "a closed task has no open steps",
          )
      }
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
    assert.equal(
      counts.tasks,
      plan.projects.reduce(
        (sum, project) =>
          sum + project.tasks.reduce((all, task) => all + 1 + task.subs.length, 0),
        0,
      ),
    )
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
  refused({ longTurns: -1 }, "longTurns")
  refused({ longTurns: 1.5 }, "longTurns")
  refused({ projects: 65 }, "projects")
  refused({ chats: 201 }, "chats")
  refused({ chatTurns: 0 }, "chatTurns")
  refused({ loose: 1.5 }, "loose")
  refused({ widgets: 3 }, "widgets")
  assert.equal(demoPlan(demoSpec({ longTurns: 0 })).long, null)
  assert.deepEqual(demoSpec({ chats: 5 }).chats, [5, 5])
})
