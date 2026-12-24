import { describe, expect, it } from "vitest"
import {
  endChoices,
  endFromDateField,
  hasEnded,
  guestChats,
  listedChats,
  projectChatsAnswered,
  projectChatsKept,
  projectChatsSettled,
  type ProjectChats,
  type ProjectChatsRead,
  type SharedChatRow,
  offeredAccess,
  personSubject,
  reachingShare,
  receivedWork,
  shareStatus,
  subjectName,
  type Share,
  type SharesRead,
} from "./shares"
import type { SessionSummary } from "../../workspace/model/workspace-index"

const base: Share = {
  work: { kind: "conversation", id: "c1" },
  subject: { kind: "person", id: "kai" },
  access: "read",
  ended: false,
  revision: 1,
  title: "Reconnect after sleep",
  owner: { kind: "person", id: "mira" },
}

function read(...shares: Share[]): SharesRead {
  return { shares, nowMs: 1_000 }
}

describe("shares as the window reads them", () => {
  it("lists, reaches and offers by one test: a share whose work is gone does none of them", () => {
    const { owner: _gone, ...ownerless } = base
    const shares = [ownerless, { ...base, ended: true }, base]
    for (const share of shares) {
      const one = read(share)
      const live = receivedWork(one).length === 1
      expect(reachingShare(one, base.work) !== undefined).toBe(live)
      expect(offeredAccess(one, base.work) !== undefined).toBe(live)
    }
    expect(receivedWork(read(ownerless))).toEqual([])
  })

  it("ends by the gateway's clock, at its end and after", () => {
    expect(hasEnded(undefined, 5)).toBe(false)
    expect(hasEnded(6, 5)).toBe(false)
    expect(hasEnded(5, 5)).toBe(true)
  })

  it("says access, then its end, then that it ended", () => {
    expect(shareStatus(base)).toBe("Can read")
    const ends = new Date(2026, 11, 10, 23, 59).getTime()
    expect(shareStatus({ ...base, access: "use", endsAtMs: ends })).toBe(
      "Can use · until Thu, Dec 10",
    )
    expect(shareStatus({ ...base, endsAtMs: ends, ended: true })).toBe(
      "Ended Thu, Dec 10",
    )
  })

  it("names a subject by the organization's list, and someone unlisted as Someone", () => {
    const candidates = {
      people: [
        { id: "me", name: "You", you: true },
        { id: "p2", name: "Ada Lovelace", you: false },
      ],
      teams: [{ id: "g1", name: "Design", people: 3 }],
      complete: true,
    }
    expect(subjectName({ kind: "group", id: "g1" }, candidates)).toBe("Design")
    expect(subjectName({ kind: "person", id: "me" }, candidates)).toBe("You")
    expect(subjectName({ kind: "person", id: "p2" }, candidates)).toBe("Ada Lovelace")
    expect(subjectName({ kind: "person", id: "gone" }, candidates)).toBe("Someone")
    expect(subjectName({ kind: "group", id: "gone" }, candidates)).toBe("A team")
  })

  it("resolves a qualified principal with Unicode separators without matching a local duplicate", () => {
    const organization = { organizationId: "studio", name: "Studio" }
    const candidates = {
      people: [
        { id: "ka\u2028i\u2029x", name: "Local Kai", you: false },
        { id: "ka\u2028i\u2029x", name: "Studio Kai", you: false, organization },
      ],
      teams: [],
      complete: true,
    }
    expect(subjectName(personSubject("org:studio/ka\u2028i\u2029x"), candidates)).toBe(
      "Studio Kai",
    )
    expect(
      subjectName({ kind: "person", id: "org:studio/ka\u2028i\u2029x" }, candidates),
    ).toBe("Studio Kai")
    expect(subjectName(personSubject("org:other/ka\u2028i\u2029x"), candidates)).toBe(
      "Someone",
    )
    expect(subjectName(personSubject("ka\u2028i\u2029x"), candidates)).toBe("Local Kai")
  })

  it("offers end dates after now, each at the end of its day", () => {
    const now = new Date(2026, 11, 3, 9).getTime()
    for (const choice of endChoices(now)) {
      expect(choice.endsAtMs).toBeGreaterThan(now)
      expect(new Date(choice.endsAtMs).getHours()).toBe(23)
    }
    expect(endFromDateField("2026-12-10")).toBe(
      new Date(2026, 11, 10, 23, 59, 59, 999).getTime(),
    )
    expect(endFromDateField("")).toBeUndefined()
  })

  it("lists each piece of work once, with the most access, leaving out ended and gone work", () => {
    const rows = receivedWork(
      read(
        base,
        { ...base, subject: { kind: "group", id: "g1" }, access: "comment" },
        { ...base, work: { kind: "issue", id: "i1" }, ended: true },
        { ...base, work: { kind: "issue", id: "i2" }, owner: undefined },
        { ...base, work: { kind: "conversation", id: "untitled" }, title: undefined },
      ),
    )
    expect(rows.map((row) => row.work.id)).toEqual([base.work.id, "untitled"])
    expect(rows[0]?.access).toBe("comment")
  })

  it("reaches a chat through a share on it or on the project it leads, never an ended one", () => {
    const project: Share = {
      ...base,
      work: { kind: "channel", id: "p1" },
      access: "use",
      lead: "c2",
    }
    expect(reachingShare(read(project), { kind: "conversation", id: "c2" })?.access).toBe(
      "use",
    )
    expect(
      reachingShare(read(project), { kind: "conversation", id: "c1" }),
    ).toBeUndefined()
    expect(
      reachingShare(read({ ...project, ended: true }), {
        kind: "conversation",
        id: "c2",
      }),
    ).toBeUndefined()
    expect(
      reachingShare(read(base, project), { kind: "conversation", id: "c1" })?.access,
    ).toBe("read")
  })

  it("holds each shared chat at the most any share gives, ends one a complete read leaves out, and keeps one a cut-short read leaves out", () => {
    const share = (over: Partial<Share>): Share => ({ ...base, ...over })
    const chat = (id: string, access: Share["access"]) =>
      share({ work: { kind: "conversation", id }, access, title: id })
    const lead = share({
      work: { kind: "channel", id: "p" },
      access: "use",
      lead: "c3",
      title: "Project",
    })
    const first = guestChats([], {
      shares: [chat("c1", "read"), chat("c1", "comment"), chat("c2", "use"), lead],
      nowMs: 1,
    })
    expect(first).toEqual([
      {
        conversationId: "c1",
        access: "comment",
        owner: { kind: "person", id: "mira" },
        title: "c1",
      },
      {
        conversationId: "c2",
        access: "use",
        owner: { kind: "person", id: "mira" },
        title: "c2",
      },
      {
        conversationId: "c3",
        access: "use",
        owner: { kind: "person", id: "mira" },
        title: "Project lead",
        channelId: "p",
      },
    ])
    const cut = guestChats(first, { shares: [chat("c1", "read")], nowMs: 2, more: true })
    expect(cut.find((each) => each.conversationId === "c2")?.access).toBe("use")
    expect(cut.find((each) => each.conversationId === "c1")?.access).toBe("read")
    const whole = guestChats(cut, { shares: [chat("c1", "read")], nowMs: 3 })
    expect(whole.find((each) => each.conversationId === "c2")?.access).toBe("ended")
    expect(whole.find((each) => each.conversationId === "c3")?.access).toBe("ended")
    const back = guestChats(whole, { shares: [chat("c2", "comment")], nowMs: 4 })
    expect(back.find((each) => each.conversationId === "c2")?.access).toBe("comment")
  })

  const row = (id: string): SharedChatRow => ({
    conversationId: id,
    title: `chat ${id}`,
  })

  it("holds a project's chats as the newest answer said, whatever order answers come in", () => {
    const answers: ProjectChatsRead[] = []
    for (const seq of [1, 2, 3])
      for (const rows of [[], ["a"], ["b"], ["a", "b"]])
        for (const complete of [true, false])
          answers.push({ seq, rows: rows.map(row), complete })
    const ids = (read: ProjectChatsRead | undefined) =>
      (read?.rows ?? []).map((each) => each.conversationId).sort()
    for (const first of answers)
      for (const second of answers) {
        if (first.seq === second.seq) continue
        for (const order of [
          [first, second],
          [second, first],
        ]) {
          let held: ProjectChatsRead | undefined
          const answered = new Set<string>()
          for (const answer of order) {
            held = projectChatsAnswered(held, answer)
            for (const each of answer.rows) answered.add(each.conversationId)
          }
          const newest = first.seq > second.seq ? first : second
          expect(held?.seq).toBe(newest.seq)
          if (newest.complete) expect(ids(held)).toEqual(ids(newest))
          for (const id of ids(held)) expect(answered.has(id)).toBe(true)
          for (const id of ids(newest)) expect(ids(held)).toContain(id)
        }
      }
  })

  it("lists a shared project's chats as guests at the most any share gives, with their rows", () => {
    const project = { ...base, work: { kind: "channel" as const, id: "p" }, lead: "a" }
    const projects = new Map([
      ["p", { read: { seq: 1, rows: [row("a"), row("b")], complete: true } }],
    ])
    const shares = read(project, {
      ...base,
      work: { kind: "conversation", id: "b" },
      access: "use",
    })
    const guests = guestChats([], shares, projects)
    expect(
      guests.map((each) => [each.conversationId, each.access, each.row?.title]),
    ).toEqual([
      ["a", "read", "chat a"],
      ["b", "use", "chat b"],
    ])
    const stopped = guestChats(guests, read(), projects)
    expect(stopped.map((each) => each.access)).toEqual(["ended", "ended"])
  })

  it("lists a project's chats by its newest answer and its lead, whatever other guest chats the window holds", () => {
    const summary = (id: string) => ({ id }) as SessionSummary
    const guests = { a: summary("a"), b: summary("b"), gone: summary("gone") }
    const listed = { seq: 2, rows: [row("b")], complete: true }
    expect(listedChats(guests, listed, "a").map((each) => each.id)).toEqual(["b", "a"])
    expect(listedChats(guests, { seq: 3, rows: [], complete: true }, undefined)).toEqual(
      [],
    )
    expect(listedChats(guests, listed, "missing").map((each) => each.id)).toEqual(["b"])
    expect(listedChats(guests, listed, "constructor").map((each) => each.id)).toEqual([
      "b",
    ])
  })

  it("finds a project's chats on another gateway by the ids the window holds them under", () => {
    const summary = (id: string) => ({ id }) as SessionSummary
    const guests = { "there:a": summary("there:a"), b: summary("b") }
    const listed = { seq: 2, rows: [row("b")], complete: true }
    const there = (id: string) => `there:${id}`
    expect(listedChats(guests, listed, "a", there).map((each) => each.id)).toEqual([
      "there:a",
    ])
  })

  it("keeps a shared project's lead in its project when shares.listSessions did not list it, whatever share reaches it", () => {
    const project = { ...base, work: { kind: "channel" as const, id: "p" }, lead: "a" }
    const direct = {
      ...base,
      work: { kind: "conversation" as const, id: "a" },
      access: "use" as const,
    }
    for (const shares of [read(project), read(project, direct), read(direct, project)]) {
      const [lead] = guestChats([], shares, new Map())
      expect(lead).toMatchObject({
        conversationId: "a",
        channelId: "p",
        title: "Reconnect after sleep lead",
      })
    }
    const listed = new Map([
      ["p", { read: { seq: 1, rows: [row("a")], complete: true } }],
    ])
    expect(guestChats([], read(project), listed)[0]?.row).toEqual(row("a"))
  })

  it("holds a project's chats and its newest failure by every order of answers and failures", () => {
    const shared = read({ ...base, work: { kind: "channel", id: "p" } })
    type Outcome =
      | { seq: number; fails: true }
      | { seq: number; fails: false; rows: string[]; complete: boolean }
    const choices = (seq: number): Outcome[] => [
      { seq, fails: true },
      ...[[], ["a"], ["a", "b"]].flatMap((rows) =>
        [true, false].map((complete) => ({ seq, fails: false as const, rows, complete })),
      ),
    ]
    const orders = <T>(items: T[]): T[][] =>
      items.length <= 1
        ? [items]
        : items.flatMap((item, at) =>
            orders(items.filter((_, other) => other !== at)).map((rest) => [
              item,
              ...rest,
            ]),
          )
    let checked = 0
    for (const first of choices(1))
      for (const second of choices(2))
        for (const third of choices(3))
          for (const order of orders([first, second, third])) {
            let held: ProjectChats = new Map()
            let answered: ProjectChatsRead | undefined
            const settledSoFar: Outcome[] = []
            for (const outcome of order) {
              held = projectChatsSettled(
                held,
                shared,
                "p",
                outcome.fails
                  ? { seq: outcome.seq }
                  : {
                      seq: outcome.seq,
                      answer: { rows: outcome.rows.map(row), complete: outcome.complete },
                    },
              )
              if (!outcome.fails)
                answered = projectChatsAnswered(answered, {
                  seq: outcome.seq,
                  rows: outcome.rows.map(row),
                  complete: outcome.complete,
                })
              settledSoFar.push(outcome)
              const entry = held.get("p")
              expect(entry?.read).toEqual(answered)
              const newest = settledSoFar.reduce((a, b) => (b.seq > a.seq ? b : a))
              expect(entry?.failedSeq).toBe(newest.fails ? newest.seq : undefined)
              checked += 1
            }
          }
    expect(checked).toBe(7 * 7 * 7 * 6 * 3)
  })

  it("lets go of a project's chats only on a whole read that no longer shares it", () => {
    const project = { ...base, work: { kind: "channel" as const, id: "p" } }
    const held: ProjectChats = new Map([
      ["p", { read: { seq: 1, rows: [row("a")], complete: true } }],
    ])
    expect(projectChatsKept(held, read(project))).toBe(held)
    expect(projectChatsKept(held, { shares: [], nowMs: 1, more: true })).toBe(held)
    expect(projectChatsKept(held, read()).has("p")).toBe(false)
    const late = { seq: 2, answer: { rows: [row("b")], complete: true } }
    expect(projectChatsSettled(new Map(), read(), "p", late).has("p")).toBe(false)
    expect(
      projectChatsSettled(new Map(), { shares: [], nowMs: 1, more: true }, "p", late).get(
        "p",
      )?.read?.rows,
    ).toEqual([row("b")])
  })
})
