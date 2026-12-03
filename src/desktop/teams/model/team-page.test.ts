import { describe, expect, it } from "vitest"
import {
  initialTeamPage,
  teamName,
  teamPageReducer,
  type TeamPageEvent,
  type TeamPageState,
} from "./team-page"

const states: readonly TeamPageState[] = [
  { kind: "idle", seq: 3 },
  { kind: "idle", seq: 3, refusal: { code: "revision_conflict", change: "move" } },
  { kind: "renaming", seq: 3, draft: "Design studio" },
  { kind: "renaming", seq: 3, draft: "  " },
  { kind: "moving", seq: 3 },
  { kind: "moving", seq: 3, pick: "platform" },
  { kind: "moving", seq: 3, pick: "labs" },
  { kind: "deleting", seq: 3 },
  { kind: "deleting", seq: 3, blocked: "owns" },
  { kind: "sending", seq: 3, change: { kind: "delete" } },
]

const events: readonly TeamPageEvent[] = [
  { type: "rename", name: "Design" },
  { type: "edit", draft: "Brand" },
  { type: "move" },
  { type: "pick", parentId: "platform" },
  { type: "delete" },
  { type: "commit", currentName: "Design", currentParent: "labs" },
  { type: "cancel" },
  { type: "settled", seq: 3 },
  { type: "settled", seq: 2 },
  { type: "refused", seq: 3, code: "group_owns_resources" },
  { type: "refused", seq: 4, code: "group_owns_resources" },
]

describe("team page", () => {
  it("keeps its rules for every state and event", () => {
    for (const state of states)
      for (const event of events) {
        const next = teamPageReducer(state, event)
        expect(next.seq).toBeGreaterThanOrEqual(state.seq)
        if (next.seq !== state.seq) {
          expect(event.type).toBe("commit")
          expect(next.kind).toBe("sending")
          expect(next.seq).toBe(state.seq + 1)
        }
        if (state.kind === "sending") {
          const answers =
            (event.type === "settled" || event.type === "refused") &&
            event.seq === state.seq
          expect(next === state).toBe(!answers)
          if (answers)
            expect(
              next.kind === "idle" ||
                (next.kind === "deleting" &&
                  state.change.kind === "delete" &&
                  event.type === "refused"),
            ).toBe(true)
        }
        if (
          (event.type === "settled" || event.type === "refused") &&
          state.kind !== "sending"
        )
          expect(next).toBe(state)
        if (next.kind === "idle" && next.refusal !== undefined)
          expect(event.type === "refused" || next === state).toBe(true)
      }
  })

  it("renames to a trimmed new name, and a blank or unchanged one just ends the edit", () => {
    const send = (draft: string) =>
      teamPageReducer(
        { kind: "renaming", seq: 0, draft },
        { type: "commit", currentName: "Design", currentParent: "labs" },
      )
    expect(send("  Design studio ")).toEqual({
      kind: "sending",
      seq: 1,
      change: { kind: "rename", name: "Design studio" },
    })
    expect(send("   ")).toEqual({ kind: "idle", seq: 0 })
    expect(send("Design")).toEqual({ kind: "idle", seq: 0 })
  })

  it("moves only to a different parent, and stays picking otherwise", () => {
    const at: TeamPageState = { kind: "moving", seq: 0, pick: "labs" }
    const commit: TeamPageEvent = {
      type: "commit",
      currentName: "Design",
      currentParent: "labs",
    }
    expect(teamPageReducer(at, commit)).toBe(at)
    expect(teamPageReducer({ ...at, pick: "platform" }, commit)).toEqual({
      kind: "sending",
      seq: 1,
      change: { kind: "move", parentId: "platform" },
    })
  })

  it("walks rename, answer, and a late answer that is dropped", () => {
    let state = teamPageReducer(initialTeamPage, { type: "rename", name: "Design" })
    state = teamPageReducer(state, { type: "edit", draft: "Studio" })
    state = teamPageReducer(state, {
      type: "commit",
      currentName: "Design",
      currentParent: "labs",
    })
    expect(state).toMatchObject({ kind: "sending", seq: 1 })
    state = teamPageReducer(state, { type: "refused", seq: 1, code: "revision_conflict" })
    expect(state).toEqual({
      kind: "idle",
      seq: 1,
      refusal: { code: "revision_conflict", change: "rename" },
    })
    const late = teamPageReducer(state, { type: "settled", seq: 1 })
    expect(late).toBe(state)
  })

  it("takes names the gateway keeps", () => {
    expect(teamName(" Brand ")).toBe("Brand")
    expect(teamName("")).toBeUndefined()
    expect(teamName("   ")).toBeUndefined()
  })
})

describe("delete refused by the gateway", () => {
  it("shows what blocks it when the gateway says why, and a plain refusal otherwise", () => {
    const sending = (code: string) =>
      teamPageReducer(
        { kind: "sending", seq: 2, change: { kind: "delete" } },
        { type: "refused", seq: 2, code },
      )
    expect(sending("group_has_children")).toEqual({
      kind: "deleting",
      seq: 2,
      blocked: "children",
    })
    expect(sending("group_owns_resources")).toEqual({
      kind: "deleting",
      seq: 2,
      blocked: "owns",
    })
    expect(sending("group_root_fixed")).toEqual({
      kind: "idle",
      seq: 2,
      refusal: { code: "group_root_fixed", change: "delete" },
    })
  })
})
