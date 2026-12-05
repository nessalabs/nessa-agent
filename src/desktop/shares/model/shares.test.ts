import { describe, expect, it } from "vitest"
import {
  endChoices,
  endFromDateField,
  hasEnded,
  guestChats,
  offeredAccess,
  reachingShare,
  receivedWork,
  shareStatus,
  subjectName,
  type Share,
  type SharesRead,
} from "./shares"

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
      "Can use · until Thu 10 Dec",
    )
    expect(shareStatus({ ...base, endsAtMs: ends, ended: true })).toBe("Ended Thu 10 Dec")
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
      { conversationId: "c1", access: "comment", title: "c1" },
      { conversationId: "c2", access: "use", title: "c2" },
      { conversationId: "c3", access: "use", title: "Project" },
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
})
