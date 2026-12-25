import { describe, expect, it } from "vitest"
import type { WorkflowForm, WorkflowRun, WorkflowRunStep } from "@nessa/client"

import {
  emptyForm,
  exitsOf,
  linkKey,
  newStep,
  reaches,
  stepOf,
  whyNoLink,
  withLink,
  withPlace,
  withStep,
  withStepAfter,
  withStepOn,
  withoutLink,
  withoutStep,
  type AddedKind,
  type Exit,
} from "./form"
import { beginning, curve, hue, inOrder, places, pointOn } from "./map"
import { allLit, askingStep, givenTo, isFilling, litAfter, wasTaken } from "./run"
import { gaveWords, label, refusalWords, sentences, stepNote } from "./words"
import { standingIn } from "./writing"

function grown(...added: readonly (readonly [Exit, AddedKind])[]): WorkflowForm {
  return added.reduce(
    (form, [exit, kind]) => withStepAfter(form, exit, newStep(form, kind)),
    emptyForm("Refunds"),
  )
}

const branching = grown(
  [{ from: "start" }, "script"],
  [{ from: "script1" }, "if"],
  [{ from: "if1", when: "yes" }, "agent"],
  [{ from: "if1", when: "no" }, "ask"],
)
const meeting = withLink(
  withStepAfter(branching, { from: "agent1" }, newStep(branching, "script")),
  { from: "ask1", when: "yes" },
  "script2",
)

function run(
  steps: Readonly<Record<string, Partial<WorkflowRunStep>>>,
  standing: WorkflowRun["standing"] = "running",
): WorkflowRun {
  return {
    runId: "r",
    workflowId: "w",
    revision: 1,
    standing,
    tries: 1,
    startedAtMs: 1,
    steps: Object.entries(steps).map(([stepId, step]) => ({
      stepId,
      standing: "done",
      ...step,
    })),
  }
}

describe("building a workflow", () => {
  it("[WORKFLOW-020|test|only-what-was-asked] adds one step and one link, and gives each choice a yes and a no", () => {
    expect(branching.steps.map(({ stepId }) => stepId)).toEqual([
      "start",
      "script1",
      "if1",
      "agent1",
      "ask1",
    ])
    expect(branching.links.map(linkKey)).toEqual([
      "start script1 ",
      "script1 if1 ",
      "if1 agent1 yes",
      "if1 ask1 no",
    ])
    const exits = branching.steps.map((step) => exitsOf(step).length)
    expect(exits).toEqual([1, 1, 2, 1, 2])
    expect(exitsOf(newStep(branching, "stop"))).toEqual([])
  })

  it("[WORKFLOW-020|test|on-a-line] puts a step between two others and leaves its no open", () => {
    const [first] = branching.links
    if (!first) throw new Error("no link")
    const after = withStepOn(branching, first, newStep(branching, "ask"))
    expect(after.links.slice(0, 2).map(linkKey)).toEqual([
      "start ask2 ",
      "ask2 script1 yes",
    ])
    expect(after.links).toHaveLength(5)
  })

  it("[WORKFLOW-020|test|no-circle] refuses a circle, a second line of the same kind, and a line to the start", () => {
    expect(whyNoLink(meeting, { from: "script2" }, "if1")).toBe("circle")
    expect(whyNoLink(meeting, { from: "script2" }, "script2")).toBe("circle")
    expect(whyNoLink(meeting, { from: "agent1" }, "script2")).toBe("there")
    expect(whyNoLink(meeting, { from: "ask1", when: "no" }, "start")).toBe("start")
    expect(whyNoLink(meeting, { from: "ask1", when: "no" }, "script2")).toBeUndefined()
    expect(withLink(meeting, { from: "script2" }, "if1")).toBe(meeting)
  })

  it("[WORKFLOW-020|test|taken-out] joins what is around a removed step, once, and keeps the start", () => {
    const without = withoutStep(meeting, "agent1")
    expect(without.links.map(linkKey)).toContain("if1 script2 yes")
    expect(reaches(without, "start", "script2")).toBe(true)
    expect(withoutStep(meeting, "start")).toBe(meeting)
    const forked = grown(
      [{ from: "start" }, "agent"],
      [{ from: "agent1" }, "script"],
      [{ from: "agent1" }, "script"],
    )
    expect(withoutStep(forked, "agent1").links.map(linkKey)).toEqual([
      "start script1 ",
      "start script2 ",
    ])
    const [first] = meeting.links
    if (!first) throw new Error("no link")
    expect(withoutLink(meeting, first).links).toHaveLength(meeting.links.length - 1)
  })

  it("[WORKFLOW-020|test|moved] keeps a moved step where it was put, within what is saved", () => {
    const moved = withPlace(branching, "if1", { x: 40.6, y: -1e9 })
    expect(stepOf(moved, "if1")?.place).toEqual({ x: 41, y: -32_000 })
    expect(places(moved).get("if1")).toEqual({ x: 41, y: -32_000 })
    const others = (at: ReturnType<typeof places>) =>
      [...at].filter(([stepId]) => stepId !== "if1")
    expect(others(places(moved))).toEqual(others(places(branching)))
  })
})

describe("the map", () => {
  it("[WORKFLOW-021|test|every-step-has-a-place] goes left to right, yes above no, and lays nothing over another", () => {
    const at = places(meeting)
    expect(inOrder(meeting)).toHaveLength(meeting.steps.length)
    for (const { from, to } of meeting.links)
      expect(at.get(to)?.x).toBeGreaterThan(at.get(from)?.x ?? Infinity)
    expect(at.get("agent1")?.y).toBeLessThan(at.get("ask1")?.y ?? -Infinity)
    const all = [...at.values()]
    for (const [index, a] of all.entries())
      for (const b of all.slice(index + 1))
        expect(Math.abs(a.x - b.x) >= 200 || Math.abs(a.y - b.y) >= 90).toBe(true)
  })

  it("[WORKFLOW-021|test|every-step-has-a-place] places sixty steps that all start together", () => {
    let wide = emptyForm("Wide")
    for (let count = 0; count < 60; count += 1)
      wide = withStepAfter(wide, { from: "start" }, newStep(wide, "script"))
    const rows = new Set([...places(wide).values()].map(({ x, y }) => `${x} ${y}`))
    expect(rows.size).toBe(61)
  })

  it("[WORKFLOW-021|test|part-of-a-line] ends a part of a line on the line", () => {
    const line = curve([0, 0], [300, 100], false)
    expect(beginning(line, 1)[3]).toEqual([300, 100])
    expect(beginning(line, 0.4)[3]).toEqual(pointOn(line, 0.4))
    expect(hue(-1, "dark")).toEqual([92, 138, 255])
    expect(hue(2, "light")).toEqual([226, 142, 40])
  })
})

describe("watching a run", () => {
  const seen = run({
    start: {},
    script1: { gave: '{"paid":84}' },
    if1: { way: "no", gave: "false" },
    agent1: { standing: "passed_by" },
    ask1: { standing: "asking" },
    script2: { standing: "next" },
  })

  it("[WORKFLOW-021|test|only-taken-lines] lights the taken lines only, one after the other", () => {
    expect(meeting.links.filter((link) => wasTaken(seen, link)).map(linkKey)).toEqual([
      "start script1 ",
      "script1 if1 ",
      "if1 ask1 no",
    ])
    let lit = litAfter(meeting, seen, new Map(), 0.35)
    expect([...lit.values()]).toEqual([0.5, 0, 0])
    expect(isFilling(lit)).toBe(true)
    for (let frame = 0; frame < 10; frame += 1) lit = litAfter(meeting, seen, lit, 0.35)
    expect(lit).toEqual(allLit(meeting, seen))
    expect(isFilling(lit)).toBe(false)
  })

  it("[WORKFLOW-021|test|your-turn] says whose turn it is and shows what led there", () => {
    expect(askingStep(seen)).toBe("ask1")
    expect(askingStep({ ...seen, standing: "stopped" })).toBeUndefined()
    expect(givenTo(meeting, seen, "ask1").map(({ stepId }) => stepId)).toEqual([
      "script1",
    ])
  })
})

describe("the words", () => {
  const upset = withStep(branching, "if1", { text: "if the customer is upset." })

  it("[WORKFLOW-022|test|reads-as-sentences] reads as sentences and never shows a script", () => {
    const read = withStep(upset, "if1", { code: "() => secret" })
    const words = sentences(read).map((line) => line.map(({ text }) => text).join(""))
    expect(words).toEqual([
      "When you press Run, begin here.",
      "First, run a script.",
      "Then check if the customer is upset.",
      "If the customer is upset, ask an agent.",
      "If not, ask me: Ask me?",
    ])
    expect(
      sentences(withoutLink(read, { from: "start", to: "script1" })).flat(),
    ).toContainEqual({
      text: "Not connected yet: ",
    })
  })

  it("[WORKFLOW-022|test|an-if-is-its-words] names an if by its words", () => {
    const step = stepOf(upset, "if1")
    if (!step) throw new Error("no if")
    expect(label(step)).toBe("The customer is upset?")
    expect(label({ ...step, text: " " })).toBe("If…")
    expect(label({ ...step, text: "", code: "() => 1" })).toBe("Your script says yes?")
    expect(stepNote(step, { stepId: "if1", standing: "done", way: "no" })).toBe("No")
  })

  it.each([
    ['"Hello\\nthere"', "Hello\nthere"],
    ['"cut \\"of', 'cut "of…'],
    ['{"paid":84,"ok":true}', "paid: 84, ok: Yes"],
    ["[1,2]", "1, 2"],
    ["null", "Nothing"],
    [undefined, ""],
  ])("[WORKFLOW-022|test|what-a-step-gave] shows %s in words", (json, words) => {
    expect(gaveWords(json)).toBe(words)
  })

  it("[WORKFLOW-022|test|refusals] never shows a code", () => {
    for (const code of ["not_allowed", "toString", undefined])
      expect(refusalWords(code)).toMatch(/\.$/)
    expect(refusalWords("toString")).toBe(refusalWords(undefined))
  })
})

describe("words for what was cut", () => {
  it.each([
    ['{"orders":[{"id":1,"paid":true},{"id":2,"pa', "orders: id: 1, paid: Yes, id: 2…"],
    ['{"note":"a \\"b', 'note: a "b…'],
    ['{"note":"a\\u00', "note: a…"],
    ["[1,2,3", "1, 2…"],
    ['{"a":{"b":1},"c":"x', "a: b: 1, c: x…"],
  ])("[WORKFLOW-022|test|what-a-step-gave] reads %s without its signs", (json, words) => {
    expect(gaveWords(json)).toBe(words)
  })

  it.each([
    [["running", "injected"], "writing"],
    [["running", "cancelled"], "writing"],
    [["completed", "injected"], "done"],
    [["completed", "cancelled"], "done"],
    [["failed"], "stopped"],
    [["injected"], "stopped"],
    [["failed", "failed", "completed"], "done"],
    [["failed", "failed", "failed"], "stopped"],
  ])("[WORKFLOW-026|test|ends] a chat with %j stands at %s", (statuses, standing) => {
    const messages = statuses.map((status, turn) => ({
      turnId: `t${turn}`,
      status,
      ...(turn > 0 && statuses[0] === "failed" ? { resumedFrom: `t${turn - 1}` } : {}),
    }))
    const chat = { messages, pending: [], permissions: [], questions: [] }
    expect(standingIn(chat as unknown as Parameters<typeof standingIn>[0], "t0")).toBe(
      standing,
    )
  })
})
