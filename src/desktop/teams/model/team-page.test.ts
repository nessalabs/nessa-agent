import { describe, expect, it } from "vitest"
import {
  initialTeamPage,
  sendTeamChange,
  teamName,
  type TeamChanges,
  teamPageReducer,
  type TeamPageEvent,
  type TeamPageState,
} from "./team-page"

const states: readonly TeamPageState[] = [
  { kind: "idle", seq: 3 },
  { kind: "idle", seq: 3, refusal: { code: "revision_conflict", change: "move" } },
  { kind: "renaming", seq: 3, draft: "Design studio" },
  { kind: "renaming", seq: 3, draft: "  " },
  {
    kind: "naming",
    seq: 3,
    principalId: "p1",
    revision: 4,
    was: "Ada",
    draft: "Ada Lovelace",
  },
  { kind: "naming", seq: 3, principalId: "p1", revision: 4, was: "Ada", draft: " Ada " },
  { kind: "naming", seq: 3, principalId: "p1", revision: 4, was: undefined, draft: "" },
  { kind: "moving", seq: 3 },
  { kind: "moving", seq: 3, pick: "platform" },
  { kind: "moving", seq: 3, pick: "labs" },
  { kind: "deleting", seq: 3 },
  { kind: "deleting", seq: 3, blocked: "owns" },
  { kind: "sending", seq: 3, change: { kind: "delete" } },
  { kind: "adding", seq: 3, picks: [] },
  { kind: "adding", seq: 3, picks: ["m1", "m2"] },
  { kind: "sending", seq: 3, change: { kind: "add", membershipIds: ["m1"] } },
  { kind: "sending", seq: 3, change: { kind: "remove", membershipId: "m1" } },
  {
    kind: "sending",
    seq: 3,
    change: { kind: "name", principalId: "p1", name: "Grace", revision: 4 },
  },
]

const events: readonly TeamPageEvent[] = [
  { type: "rename", name: "Design" },
  { type: "edit", draft: "Brand" },
  { type: "namePerson", principalId: "p2", revision: 5, name: "Grace" },
  { type: "namePerson", principalId: "p3", revision: 5, name: undefined },
  { type: "move" },
  { type: "pick", parentId: "platform" },
  { type: "delete" },
  { type: "addPeople" },
  { type: "picks", membershipIds: ["m2"] },
  { type: "remove", membershipId: "m3" },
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
          expect(event.type === "commit" || event.type === "remove").toBe(true)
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

  it("renames a person to a new name the registry keeps, and ends the edit otherwise", () => {
    const commit: TeamPageEvent = {
      type: "commit",
      currentName: "Design",
      currentParent: null,
    }
    let state = teamPageReducer(initialTeamPage, {
      type: "namePerson",
      principalId: "p1",
      revision: 7,
      name: "Ada",
    })
    expect(state).toEqual({
      kind: "naming",
      seq: 0,
      principalId: "p1",
      revision: 7,
      was: "Ada",
      draft: "Ada",
    })
    expect(teamPageReducer(state, commit)).toEqual({ kind: "idle", seq: 0 })
    state = teamPageReducer(state, { type: "edit", draft: " Ada Lovelace " })
    expect(teamPageReducer(state, commit)).toEqual({
      kind: "sending",
      seq: 1,
      change: { kind: "name", principalId: "p1", name: "Ada Lovelace", revision: 7 },
    })
    for (const draft of ["", "   "])
      expect(teamPageReducer({ ...state, draft } as TeamPageState, commit)).toEqual({
        kind: "idle",
        seq: 0,
      })
    expect(
      teamPageReducer({ ...state, draft: "a".repeat(65) } as TeamPageState, commit),
    ).toMatchObject({ kind: "sending", change: { name: "a".repeat(65) } })
    const unnamed = teamPageReducer(initialTeamPage, {
      type: "namePerson",
      principalId: "p9",
      revision: 7,
      name: undefined,
    })
    expect(unnamed).toMatchObject({ kind: "naming", draft: "" })
    expect(
      teamPageReducer({ ...unnamed, draft: "Grace" } as TeamPageState, commit),
    ).toMatchObject({ kind: "sending", change: { kind: "name", name: "Grace" } })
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

describe("adding and removing people", () => {
  it("sends the people picked, and nothing when none are", () => {
    const commit: TeamPageEvent = {
      type: "commit",
      currentName: "Design",
      currentParent: "labs",
    }
    let state = teamPageReducer(initialTeamPage, { type: "addPeople" })
    expect(teamPageReducer(state, commit)).toBe(state)
    state = teamPageReducer(state, { type: "picks", membershipIds: ["m1", "m4"] })
    expect(teamPageReducer(state, commit)).toEqual({
      kind: "sending",
      seq: 1,
      change: { kind: "add", membershipIds: ["m1", "m4"] },
    })
    expect(teamPageReducer(state, { type: "cancel" })).toEqual({ kind: "idle", seq: 0 })
  })

  it("removes straight from the page, and shows a refusal where it was asked", () => {
    const sending = teamPageReducer(initialTeamPage, {
      type: "remove",
      membershipId: "m2",
    })
    expect(sending).toEqual({
      kind: "sending",
      seq: 1,
      change: { kind: "remove", membershipId: "m2" },
    })
    expect(
      teamPageReducer(sending, { type: "refused", seq: 1, code: "revision_conflict" }),
    ).toEqual({
      kind: "idle",
      seq: 1,
      refusal: { code: "revision_conflict", change: "remove" },
    })
  })
})

type Outcome = "saved" | "done" | "refused"

const failure = (code: string) => Object.assign(new Error(code), { code })

function registry(outcomes: readonly Outcome[]) {
  let rev = 10
  const named: number[] = []
  const sent: string[] = []
  let next = 0
  const answer = async (revision: number, membershipId: string) => {
    named.push(revision)
    sent.push(membershipId)
    const outcome = outcomes[next++] ?? "saved"
    if (revision !== rev) throw failure("revision_conflict")
    if (outcome === "refused") throw failure("group_capacity")
    if (outcome === "done") throw failure("group_already_member")
    rev += 1
    return rev
  }
  const changes: TeamChanges = {
    rename: () => Promise.reject(new Error("not asked")),
    move: () => Promise.reject(new Error("not asked")),
    delete: () => Promise.reject(new Error("not asked")),
    addMember: (revision, _team, membershipId) => answer(revision, membershipId),
    removeMember: (revision, _team, membershipId) => answer(revision, membershipId),
    renamePerson: () => Promise.reject(new Error("not asked")),
  }
  return { changes, named, sent, rev: () => rev }
}

const codeOf = (error: unknown) => (error as { code?: string }).code

describe("sendTeamChange", () => {
  it("adds in turn, each naming the revision the last answer left, and stops at a refusal", async () => {
    const outcomes: Outcome[] = ["saved", "done", "refused"]
    const kinds = [0, 1, 2, 3]
    for (let seed = 0; seed < 81 * 3; seed += 1) {
      const plan = kinds.map(
        (at) => outcomes[Math.floor(seed / 3 ** at) % 3],
      ) as Outcome[]
      const people = plan.map((_, at) => `m${at}`)
      const { changes, named, sent, rev } = registry(plan)
      const refusedAt = plan.indexOf("refused")
      const sending = sendTeamChange(
        changes,
        10,
        "design",
        { kind: "add", membershipIds: people },
        codeOf,
      )
      if (refusedAt >= 0) await expect(sending).rejects.toThrow("group_capacity")
      else expect(await sending).toBe(rev())
      const reached = refusedAt >= 0 ? refusedAt + 1 : people.length
      expect(sent).toEqual(people.slice(0, reached))
      let expected = 10
      for (let at = 0; at < reached; at += 1) {
        expect(named[at]).toBe(expected)
        if (plan[at] === "saved") expected += 1
      }
    }
  })

  it("takes a removal the registry already holds as made", async () => {
    const { changes } = registry(["done"])
    const remove = {
      ...changes,
      removeMember: () => Promise.reject(failure("group_not_member")),
    }
    await expect(
      sendTeamChange(
        remove,
        10,
        "design",
        { kind: "remove", membershipId: "m1" },
        codeOf,
      ),
    ).resolves.toBe(10)
    await expect(
      sendTeamChange(
        changes,
        10,
        "design",
        { kind: "remove", membershipId: "m1" },
        codeOf,
      ),
    ).rejects.toThrow("group_already_member")
  })

  it("renames a person at the revision the name was read at, not the list's", async () => {
    const asked: unknown[] = []
    const { changes } = registry([])
    const naming: TeamChanges = {
      ...changes,
      renamePerson: (revision, principalId, name) => {
        asked.push([revision, principalId, name])
        return Promise.resolve(revision + 1)
      },
    }
    await expect(
      sendTeamChange(
        naming,
        12,
        "design",
        { kind: "name", principalId: "p1", name: "Ada", revision: 9 },
        codeOf,
      ),
    ).resolves.toBe(10)
    expect(asked).toEqual([[9, "p1", "Ada"]])
  })
})
