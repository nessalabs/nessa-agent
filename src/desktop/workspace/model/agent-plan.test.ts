import { describe, expect, it } from "vitest"
import { agentPlan, planSteps, type PlanToolCall, type PlanTurn } from "./agent-plan"

const inputs = {
  open: JSON.stringify({
    steps: [
      { text: "a", status: "done" },
      { text: "b", status: "in_progress" },
    ],
  }),
  done: JSON.stringify({
    steps: [
      { text: "a", status: "done" },
      { text: "b", status: "skipped", note: "no need" },
    ],
  }),
  empty: JSON.stringify({ steps: [] }),
  bad: JSON.stringify({ steps: [{ text: "a", status: "completed" }] }),
} as const
type Kind = keyof typeof inputs | "refused" | "other"
const KINDS: Kind[] = ["open", "done", "empty", "bad", "refused", "other"]

function call(executionId: string, index: number, kind: Kind): PlanToolCall {
  return {
    executionId,
    toolId: `t${index}`,
    status: kind === "refused" ? "failed" : "completed",
    input: kind === "refused" || kind === "other" ? inputs.open : inputs[kind],
    mcp: { server: kind === "other" ? "elsewhere" : "nessa-agents", tool: "update_plan" },
  }
}

function* conversations(): Generator<{
  turns: PlanTurn[]
  tools: PlanToolCall[]
  kinds: Kind[]
}> {
  for (let turnCount = 0; turnCount <= 3; turnCount++) {
    for (let working = 0; working < 2 ** turnCount; working++) {
      const turns = Array.from({ length: turnCount }, (_, i) => ({
        executionId: `e${i}`,
        working: Boolean(working & (1 << i)),
      }))
      for (let callCount = 0; callCount <= 3; callCount++) {
        const combos = (KINDS.length * Math.max(turnCount, 1)) ** callCount
        for (let code = 0; code < combos; code++) {
          let rest = code
          const tools: PlanToolCall[] = []
          const kinds: Kind[] = []
          for (let i = 0; i < callCount; i++) {
            const kind = KINDS[rest % KINDS.length]!
            rest = Math.floor(rest / KINDS.length)
            const turn = turnCount === 0 ? 0 : rest % turnCount
            rest = Math.floor(rest / Math.max(turnCount, 1))
            tools.push(call(`e${turn}`, i, kind))
            kinds.push(kind)
          }
          yield { turns, tools, kinds }
        }
      }
    }
  }
}

describe("agentPlan", () => {
  it("shows the newest successful plan call, by turn then call, and only while it matters", () => {
    let checked = 0
    for (const { turns, tools, kinds } of conversations()) {
      const order = new Map(turns.map((turn, index) => [turn.executionId, index]))
      const valid = tools
        .map((tool, index) => ({ tool, index, kind: kinds[index]! }))
        .filter(
          ({ tool, kind }) =>
            order.has(tool.executionId) && ["open", "done", "empty"].includes(kind),
        )
        .sort(
          (a, b) =>
            order.get(a.tool.executionId)! - order.get(b.tool.executionId)! ||
            a.index - b.index,
        )
      const newest = valid.at(-1)
      const plan = agentPlan(turns, tools)
      if (!newest || newest.kind === "empty") {
        expect(plan).toBeUndefined()
        continue
      }
      const at = order.get(newest.tool.executionId)!
      const laterTurn = at < turns.length - 1
      if (newest.kind === "done" && laterTurn) {
        expect(plan).toBeUndefined()
        continue
      }
      expect(plan?.version).toBe(`${newest.tool.executionId}/${newest.tool.toolId}`)
      expect(plan?.running).toBe(turns.slice(at).some((turn) => turn.working))
      checked++
    }
    expect(checked).toBeGreaterThan(1000)
  })

  it("reads only well-formed plans", () => {
    expect(planSteps("not json")).toBeUndefined()
    expect(planSteps("[]")).toBeUndefined()
    expect(
      planSteps(JSON.stringify({ steps: [{ text: " ", status: "done" }] })),
    ).toBeUndefined()
    expect(
      planSteps(JSON.stringify({ steps: [{ text: "a\nb", status: "done" }] })),
    ).toBeUndefined()
    expect(
      planSteps(JSON.stringify({ steps: [{ text: "a", status: "done", note: 3 }] })),
    ).toBeUndefined()
    expect(
      planSteps(
        JSON.stringify({
          steps: Array.from({ length: 65 }, () => ({ text: "a", status: "done" })),
        }),
      ),
    ).toBeUndefined()
    expect(
      planSteps(
        JSON.stringify({ steps: [{ text: " a ", status: "failed", note: "why" }] }),
      ),
    ).toEqual([{ text: "a", status: "failed", note: "why" }])
  })
})
