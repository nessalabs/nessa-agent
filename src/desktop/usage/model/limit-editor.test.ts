import { describe, expect, it } from "vitest"
import { microsOf } from "./cost"
import {
  closedLimitEditor,
  limitEditorReducer,
  type LimitEditorEvent,
  type LimitEditorState,
} from "./limit-editor"
import type { LimitScope } from "./limits"

const scopes: readonly LimitScope[] = [
  { kind: "organization" },
  { kind: "team", id: "design" },
]
const drafts = ["", "5", "x"]
const periods = ["day", "month"] as const
const seqs = [0, 1, 2, 3]

const events: readonly LimitEditorEvent[] = [
  ...scopes.flatMap((scope) =>
    periods.flatMap((period) =>
      drafts.map((draft) => ({ type: "open" as const, scope, period, draft })),
    ),
  ),
  ...periods.flatMap((period) =>
    drafts.map((draft) => ({ type: "period" as const, period, draft })),
  ),
  ...drafts.map((draft) => ({ type: "draft" as const, draft })),
  { type: "save" },
  { type: "remove" },
  { type: "cancel" },
  ...seqs.map((seq) => ({ type: "settled" as const, seq })),
  ...seqs.flatMap((seq) => [
    { type: "refused" as const, seq, code: undefined },
    { type: "refused" as const, seq, code: "revision_conflict" },
  ]),
]

function reachable(depth: number): readonly LimitEditorState[] {
  const seen = new Map<string, LimitEditorState>()
  let frontier: LimitEditorState[] = [closedLimitEditor]
  seen.set(JSON.stringify(closedLimitEditor), closedLimitEditor)
  for (let step = 0; step < depth; step += 1) {
    const next: LimitEditorState[] = []
    for (const state of frontier)
      for (const event of events) {
        const after = limitEditorReducer(state, event)
        const key = JSON.stringify(after)
        if (seen.has(key)) continue
        seen.set(key, after)
        next.push(after)
      }
    frontier = next
  }
  return [...seen.values()]
}

describe("limit editor", () => {
  const states = reachable(6)

  it("[USAGE-001|property|every-step] holds its rules from every reachable state", () => {
    expect(states.some((state) => state.kind === "sending" && state.seq === 3)).toBe(true)
    expect(
      states.some((state) => state.kind === "editing" && state.refusal !== undefined),
    ).toBe(true)
    for (const state of states)
      for (const event of events) {
        const after = limitEditorReducer(state, event)
        expect(after.seq).toBeGreaterThanOrEqual(state.seq)
        if (after.kind === "sending" && after !== state) {
          expect(state.kind).toBe("editing")
          expect(after.seq).toBe(state.seq + 1)
          expect(["save", "remove"]).toContain(event.type)
          if (after.change.kind === "set")
            expect(after.change.limitMicros).toBe(microsOf(after.draft))
        } else {
          expect(after.seq).toBe(state.seq)
        }
        if (state.kind === "sending") {
          const own =
            (event.type === "settled" || event.type === "refused") &&
            event.seq === state.seq
          if (!own) expect(after).toBe(state)
          if (own && event.type === "settled") expect(after.kind).toBe("closed")
          if (own && event.type === "refused") {
            expect(after).toMatchObject({
              kind: "editing",
              scope: state.scope,
              period: state.period,
              draft: state.draft,
              refusal: { code: event.code, change: state.change.kind },
            })
          }
        } else if (event.type === "settled" || event.type === "refused") {
          expect(after).toBe(state)
        }
        if (event.type === "save" && state.kind === "editing")
          expect(after.kind).toBe(
            microsOf(state.draft) === undefined ? "editing" : "sending",
          )
      }
  })

  it("opens on a scope, takes typing, and closes on cancel", () => {
    const scope = scopes[1]!
    let state = limitEditorReducer(closedLimitEditor, {
      type: "open",
      scope,
      period: "month",
      draft: "400",
    })
    state = limitEditorReducer(state, { type: "draft", draft: "450" })
    state = limitEditorReducer(state, { type: "period", period: "day", draft: "" })
    expect(state).toEqual({ kind: "editing", seq: 0, scope, period: "day", draft: "" })
    expect(limitEditorReducer(state, { type: "cancel" })).toEqual({
      kind: "closed",
      seq: 0,
    })
  })

  it("drops the answer to an older change", () => {
    const scope = scopes[0]!
    const open = { type: "open" as const, scope, period: "month" as const, draft: "5" }
    let state = limitEditorReducer(closedLimitEditor, open)
    state = limitEditorReducer(state, { type: "save" })
    state = limitEditorReducer(state, {
      type: "refused",
      seq: 1,
      code: "revision_conflict",
    })
    state = limitEditorReducer(state, { type: "save" })
    expect(state).toMatchObject({ kind: "sending", seq: 2 })
    expect(limitEditorReducer(state, { type: "settled", seq: 1 })).toBe(state)
    expect(limitEditorReducer(state, { type: "settled", seq: 2 }).kind).toBe("closed")
  })
})
