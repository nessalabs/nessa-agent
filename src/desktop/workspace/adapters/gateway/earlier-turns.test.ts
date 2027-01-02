import type { SessionEarlier, SessionMessage } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { view } from "./fake-gateway"
import {
  absorbed,
  joined,
  sameEarlier,
  nextRead,
  noTurns,
  readAdvanced,
  startOf,
  withEarlier,
  withPage,
  type EarlierTurns,
} from "./earlier-turns"

const conversationId = "00000000-0000-4000-8000-000000000001"

const turn = (
  id: string,
  place: number,
  texts: readonly string[],
  change: Partial<SessionMessage> = {},
): SessionMessage => ({
  turnId: id,
  turn: place,
  userText: `asked ${id}`,
  attachments: [],
  files: [],
  status: "completed",
  parts: texts.map((text, offset) => ({
    offset,
    kind: "text",
    text,
    toolId: "",
    noticeId: "",
  })),
  ...change,
})

const page = (messages: readonly SessionMessage[], more: boolean): SessionEarlier => ({
  sessionId: conversationId,
  messages: [...messages],
  tools: [],
  handoffs: [],
  more,
  truncated: false,
})

const said = (messages: readonly SessionMessage[]) =>
  messages.map((message) => [
    message.turnId,
    message.userText,
    message.parts.map((part) => part.text),
  ])

describe("earlier turns", () => {
  it("joins one turn's pieces at their seam, a part cut partway one part again", () => {
    const older = turn("b", 1, ["first", "sec"])
    const newer = turn("b", 1, ["ond", "third"], {
      userText: "",
      status: "running",
      startsAt: { part: 1, byte: 3 },
    })
    const [whole] = joined([turn("a", 0, ["x"]), older], [newer]).slice(1)
    expect(whole).toMatchObject({ userText: "asked b", status: "running" })
    expect(whole?.startsAt).toBeUndefined()
    expect(whole?.parts.map((part) => part.text)).toEqual(["first", "second", "third"])
  })

  it("[WORDS-004|test|words-in-a-joined-turn] keeps the person's words the older piece has", () => {
    const personWords = [{ turnId: "x", text: "Keep it" }]
    const older = turn("b", 1, ["first"], { personWords })
    const newer = turn("b", 1, ["second"], {
      userText: "",
      startsAt: { part: 1, byte: 0 },
    })
    expect(joined([older], [newer])[0]?.personWords).toEqual(personWords)
  })

  it("[WINASK-007|test|answer-comes-with-the-message] keeps what the older piece answered", () => {
    const answered = { askId: "a", question: "Ship it?", options: ["Ship"], picked: 0 }
    const older = turn("b", 1, ["first"], { answered })
    const newer = turn("b", 1, ["second"], {
      userText: "",
      startsAt: { part: 1, byte: 0 },
    })
    expect(joined([older], [newer])[0]?.answered).toEqual(answered)
  })

  it("joins at a part's edge without merging parts", () => {
    const joinedTurns = joined(
      [turn("b", 1, ["first"])],
      [turn("b", 1, ["second"], { userText: "", startsAt: { part: 1, byte: 0 } })],
    )
    expect(said(joinedTurns)).toEqual([["b", "asked b", ["first", "second"]]])
  })

  it("says every place before the view is unread, and its fork only once the start was read", () => {
    const fork = {
      handoffId: "f",
      kind: "fork" as const,
      atMs: 1,
      turns: [{ said: "copied" }],
    }
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("e", 4, ["five"])],
      handoffs: [{ ...fork, turns: [] }],
    })
    const none = withEarlier(shown, noTurns)
    expect(none.unread).toEqual({ runs: [{ from: 0, to: 4 }], heads: [] })
    expect(none.handoffs).toEqual([])
    const some = withPage(
      noTurns,
      page([turn("c", 2, ["three"]), turn("d", 3, ["four"])], true),
      shown,
    )!
    const read = withEarlier(shown, some)
    expect(said(read.messages).map(([id]) => id)).toEqual(["c", "d", "e"])
    expect(read.unread.runs).toEqual([{ from: 0, to: 2 }])
    expect(read.earlier).toBe(true)
    expect(read.handoffs).toEqual([])
    const all = withPage(
      some,
      {
        ...page([turn("a", 0, ["one"]), turn("b", 1, ["two"])], false),
        handoffs: [fork],
      },
      shown,
    )!
    const whole = withEarlier(shown, all)
    expect(whole.messages.map((message) => message.turnId)).toEqual([
      "a",
      "b",
      "c",
      "d",
      "e",
    ])
    expect(whole.earlier).toBe(false)
    expect(whole.unread).toEqual({ runs: [], heads: [] })
    expect(whole.handoffs).toEqual([fork])
  })

  it("joins pages read in any order by place, leaving the places between unread", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("j", 9, ["ten"])],
    })
    let held: EarlierTurns = noTurns
    held = withPage(
      held,
      page([turn("f", 5, ["six"]), turn("g", 6, ["seven"])], true),
      shown,
    )!
    held = withPage(held, page([turn("b", 1, ["two"])], true), shown)!
    const read = withEarlier(shown, held)
    expect(read.messages.map((message) => message.turn)).toEqual([1, 5, 6, 9])
    expect(read.unread.runs).toEqual([
      { from: 0, to: 1 },
      { from: 2, to: 5 },
      { from: 7, to: 9 },
    ])
  })

  it("says the places a view skips between two turns it lists", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("h", 7, ["eight"]), turn("j", 9, ["ten"])],
    })
    expect(withEarlier(shown, noTurns).unread.runs).toEqual([
      { from: 0, to: 7 },
      { from: 8, to: 9 },
    ])
  })

  it("reads the most wanted unread place, back no further than the turn read before it", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("j", 9, ["ten"])],
    })
    const held = withPage(noTurns, page([turn("c", 2, ["three"])], true), shown)!
    const read = withEarlier(shown, held)
    expect(nextRead(read, [4, 6, 1])).toEqual({ place: 6, before: 7, after: 3 })
    expect(nextRead(read, [1, 0])).toEqual({ place: 1, before: 2 })
    expect(nextRead(read, [2, 9, 12])).toBeUndefined()
  })

  it("reads a turn's head before the point its piece starts at, and joins it there", () => {
    const piece = turn("e", 4, ["tail"], { userText: "", startsAt: { part: 1, byte: 0 } })
    const shown = view(conversationId, { earlier: true, messages: [piece] })
    const first = withEarlier(shown, noTurns)
    expect(first.unread).toEqual({
      runs: [{ from: 0, to: 4 }],
      heads: [4],
      headStarts: { 4: "1:0" },
    })
    const read = nextRead(first, [4])
    expect(read).toEqual({ place: 4, before: startOf(piece), end: startOf(piece) })
    const held = withPage(
      noTurns,
      page([turn("d", 3, ["four"]), turn("e", 4, ["head"])], true),
      shown,
      read?.end,
    )!
    const joinedView = withEarlier(shown, held)
    expect(said(joinedView.messages)).toEqual([
      ["d", "asked d", ["four"]],
      ["e", "asked e", ["head", "tail"]],
    ])
    expect(joinedView.unread).toEqual({ runs: [{ from: 0, to: 3 }], heads: [] })
  })

  it("refuses a page whose place another turn holds: another history", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("j", 9, ["ten"])],
    })
    const held = withPage(noTurns, page([turn("b", 1, ["two"])], true), shown)!
    expect(withPage(held, page([turn("x", 1, ["other"])], true), shown)).toBeUndefined()
  })

  it("keeps each held turn's plan on its own message, from a page or the frame before", () => {
    const plan = (executionId: string) => ({
      version: `${executionId}/1`,
      turnId: executionId,
      steps: [{ text: `plan of ${executionId}`, status: "done" as const }],
      running: false,
    })
    const previous = view(conversationId, {
      earlier: true,
      messages: [
        turn("e", 4, ["five"], { plan: plan("e") }),
        turn("f", 5, ["six"], { plan: plan("f") }),
      ],
    })
    const next = view(conversationId, {
      earlier: true,
      messages: [turn("f", 5, ["six"], { plan: plan("f") }), turn("g", 6, ["seven"])],
    })
    const read = withPage(
      noTurns,
      page([turn("b", 1, ["two"], { plan: plan("b") }), turn("c", 2, ["three"])], true),
      previous,
    )!
    const held = absorbed(read, previous, next)
    const shown = withEarlier(next, held).messages
    expect(shown.map((each) => [each.turnId, each.plan?.version])).toEqual([
      ["b", "b/1"],
      ["c", undefined],
      ["e", "e/1"],
      ["f", "f/1"],
      ["g", undefined],
    ])
  })

  it("takes a split turn's plan from the piece the view lists, so a plan the agent cleared stays cleared", () => {
    const plan = (version: string) => ({
      version,
      turnId: "e",
      steps: [{ text: "plan of e", status: "in_progress" as const }],
      running: true,
    })
    const piece = (extra: Partial<SessionMessage> = {}) =>
      turn("e", 4, ["tail"], { userText: "", startsAt: { part: 1, byte: 0 }, ...extra })
    const planned = view(conversationId, {
      earlier: true,
      messages: [piece({ plan: plan("e/1") })],
    })
    const held = withPage(
      noTurns,
      page([turn("d", 3, ["four"]), turn("e", 4, ["head"], { plan: plan("e/0") })], true),
      planned,
      startOf(piece()),
    )!
    const planOf = (shown: ReturnType<typeof withEarlier>) =>
      shown.messages.find((each) => each.turnId === "e")?.plan?.version
    expect(planOf(withEarlier(planned, held))).toBe("e/1")
    expect(
      planOf(
        withEarlier(view(conversationId, { earlier: true, messages: [piece()] }), held),
      ),
    ).toBeUndefined()
    expect(
      planOf(
        withEarlier(
          view(conversationId, {
            earlier: true,
            messages: [piece({ plan: plan("e/2") })],
          }),
          held,
        ),
      ),
    ).toBe("e/2")
  })

  it("lets a held turn whose plan changed replace the one it held", () => {
    const plan = {
      version: "b/1",
      turnId: "b",
      steps: [{ text: "x", status: "done" as const }],
      running: false,
    }
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("j", 9, ["ten"])],
    })
    const first = withPage(noTurns, page([turn("b", 1, ["two"], { plan })], true), shown)!
    const cleared = withPage(first, page([turn("b", 1, ["two"])], true), shown)!
    expect(cleared.turns.get(1)?.message.plan).toBeUndefined()
  })

  it("takes a held turn's changed card from the view and keeps it after", () => {
    const card = (version: string, state: "open" | "answered") => ({
      viewId: "0".repeat(32),
      version,
      state,
      kind: "message" as const,
      message: { to: "Mia", text: "Hi" },
      fallback: "A message to Mia.",
    })
    const messages = [turn("j", 9, ["ten"])]
    const before = view(conversationId, { earlier: true, messages })
    const read = page([turn("b", 1, ["two"], { views: [card("1.0", "open")] })], true)
    const held = withPage(noTurns, read, before)!
    const pressed = view(conversationId, {
      earlier: true,
      messages,
      changedViews: [card("1.0", "answered")],
    })
    const after = absorbed(held, before, pressed)
    const states = (turns: EarlierTurns) =>
      turns.turns.get(1)?.message.views?.map((each) => each.state)
    expect(states(after)).toEqual(["answered"])
    expect(states(absorbed(after, pressed, before))).toEqual(["answered"])
    expect(states(withPage(after, read, pressed)!)).toEqual(["answered"])
    expect(absorbed(after, pressed, pressed).turns.get(1)).toBe(after.turns.get(1))
  })

  it("gives a held turn's timer the clock the view brings (CHATVIEW-015)", () => {
    const clock = (revision: number, state: "running" | "paused") => ({
      state,
      revision,
      lengthMs: 60_000,
    })
    const timer = (viewId: string) => ({
      viewId,
      version: "1.0",
      state: "open" as const,
      kind: "timer" as const,
      timer: { label: "Tea", seconds: 60 },
      clock: clock(1, "running"),
      fallback: "A timer is running.",
    })
    const [one, other] = ["1".repeat(32), "2".repeat(32)]
    const messages = [turn("j", 9, ["ten"])]
    const before = view(conversationId, { earlier: true, messages })
    const read = page(
      [turn("b", 1, ["two"], { views: [timer(one), timer(other)] })],
      true,
    )
    const held = withPage(noTurns, read, before)!
    const paused = view(conversationId, {
      earlier: true,
      messages,
      timerClocks: [{ viewId: one, clock: clock(2, "paused") }],
    })
    const after = absorbed(held, before, paused)
    expect(after.turns.get(1)?.message.views?.map((each) => each.clock?.state)).toEqual([
      "paused",
      "running",
    ])
    expect(absorbed(after, paused, paused).turns.get(1)).toBe(after.turns.get(1))
  })

  it("keeps the turns a view moved on from as the frame before drew them", () => {
    const previous = view(conversationId, {
      earlier: true,
      messages: [turn("e", 4, ["five"]), turn("f", 5, ["six"])],
    })
    const next = view(conversationId, {
      earlier: true,
      messages: [turn("f", 5, ["six"]), turn("g", 6, ["seven"])],
    })
    const stale = withPage(noTurns, page([turn("f", 5, ["old"])], true), previous)!
    const held = absorbed(stale, previous, next)
    expect([...held.turns.keys()]).toEqual([4])
    const read = withEarlier(next, held)
    expect(said(read.messages).map(([id]) => id)).toEqual(["e", "f", "g"])
    expect(read.unread.runs).toEqual([{ from: 0, to: 4 }])
  })

  it("keeps what a frame showed before the next one's start, with nothing held of that turn", () => {
    const from = (byte: number, text: string) =>
      turn("b", 1, [text], {
        userText: "",
        status: "running",
        startsAt: { part: 0, byte },
      })
    const previous = view(conversationId, {
      earlier: true,
      messages: [from(2, "CDEFGH")],
    })
    const next = view(conversationId, { earlier: true, messages: [from(4, "EFGHIJ")] })
    const asked = nextRead(withEarlier(previous, noTurns), [1])
    expect(asked?.end).toEqual({ turnId: "b", at: { part: 0, byte: 2 } })
    const held = absorbed(noTurns, previous, next)
    expect(said(withEarlier(next, held).messages)).toEqual([["b", "", ["CDEFGHIJ"]]])
    const read = withPage(held, page([turn("b", 1, ["AB"])], false), next, asked?.end)
    if (!read) throw new Error("the head page was refused")
    const whole = withEarlier(next, read)
    expect(said(whole.messages)).toEqual([["b", "asked b", ["ABCDEFGHIJ"]]])
    expect(whole.unread).toEqual({ runs: [{ from: 0, to: 1 }], heads: [] })
  })

  it("drops a head page that no longer meets where its turn's text starts", () => {
    const partial = turn("b", 1, ["CD"], { userText: "", startsAt: { part: 0, byte: 2 } })
    const asked = startOf(partial)
    const whole = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["ABCD"])],
    })
    const read = withPage(noTurns, page([turn("b", 1, ["AB"])], false), whole, asked)
    if (!read) throw new Error("refused as another history")
    expect(said(withEarlier(whole, read).messages)).toEqual([["b", "asked b", ["ABCD"]]])
  })

  it("keeps and draws a turn read between two turns the view lists", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("c", 2, ["three"]), turn("e", 4, ["five"])],
    })
    expect(nextRead(withEarlier(shown, noTurns), [3])).toEqual({
      place: 3,
      before: 4,
      after: 3,
    })
    const held = withPage(noTurns, page([turn("d", 3, ["four"])], true), shown)
    if (!held) throw new Error("refused")
    const read = withEarlier(shown, held)
    expect(read.messages.map((message) => message.turn)).toEqual([2, 3, 4])
    expect(read.unread.runs).toEqual([{ from: 0, to: 2 }])
    const later = view(conversationId, {
      earlier: true,
      messages: [turn("e", 4, ["five"]), turn("f", 5, ["six"])],
    })
    const moved = withEarlier(later, absorbed(held, shown, later))
    expect(moved.messages.map((message) => message.turn)).toEqual([2, 3, 4, 5])
  })
  it("holds nothing of a running turn whose shown text stops short of the next start", () => {
    const from = (byte: number, text: string) =>
      turn("b", 1, [text], {
        userText: "",
        status: "running",
        startsAt: { part: 0, byte },
      })
    const previous = view(conversationId, { earlier: true, messages: [from(2, "CD")] })
    const next = view(conversationId, { earlier: true, messages: [from(6, "GHIJ")] })
    const held = absorbed(noTurns, previous, next)
    expect(held.turns.size).toBe(0)
    expect(withEarlier(next, held).unread.heads).toEqual([1])
  })

  it("holds nothing of a running turn at a part's edge past its shown text", () => {
    const previous = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["AB"], { status: "running" })],
    })
    const next = view(conversationId, {
      earlier: true,
      messages: [
        turn("b", 1, ["next"], {
          userText: "",
          status: "running",
          startsAt: { part: 1, byte: 0 },
        }),
      ],
    })
    expect(absorbed(noTurns, previous, next).turns.size).toBe(0)
  })

  it("lets go of a running turn the view stops listing, to read it again", () => {
    const previous = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["tw"], { status: "running" }), turn("c", 2, ["three"])],
    })
    const next = view(conversationId, {
      earlier: true,
      messages: [turn("c", 2, ["three"])],
    })
    const held = absorbed(noTurns, previous, next)
    expect(held.turns.size).toBe(0)
    expect(withEarlier(next, held).unread.runs).toEqual([{ from: 0, to: 2 }])
  })

  it("keeps a head with no text left at its turn's start, for the person's message", () => {
    const previous = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["AB"])],
    })
    const next = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["AB"], { userText: "", startsAt: { part: 0, byte: 0 } })],
    })
    const held = absorbed(noTurns, previous, next)
    const shown = withEarlier(next, held)
    expect(said(shown.messages)).toEqual([["b", "asked b", ["AB"]]])
    expect(shown.unread.heads).toEqual([])
  })
  it("keeps the fork of a chat that outgrows its view while open", () => {
    const fork = {
      handoffId: "f",
      kind: "fork" as const,
      atMs: 1,
      turns: [{ said: "x" }],
    }
    const whole = view(conversationId, {
      messages: [turn("a", 0, ["one"]), turn("b", 1, ["two"])],
      handoffs: [fork],
    })
    const grown = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["two"]), turn("c", 2, ["three"])],
      handoffs: [],
    })
    const shown = withEarlier(grown, absorbed(noTurns, whole, grown))
    expect(shown.earlier).toBe(false)
    expect(shown.handoffs).toEqual([fork])
  })

  it("holds no read of a running turn the view does not list, so the read is no progress", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("c", 2, ["three"]), turn("e", 4, ["five"])],
    })
    const held = withPage(
      noTurns,
      page([turn("d", 3, ["fo"], { status: "running" })], true),
      shown,
    )
    if (!held) throw new Error("refused")
    expect(held.turns.size).toBe(0)
    expect(sameEarlier(held, noTurns)).toBe(true)
  })

  it("lets go of a held head once its turn finishes, to read it as it ended", () => {
    const from = (status: "running" | "completed") =>
      turn("b", 1, ["CDEF"], { userText: "", status, startsAt: { part: 0, byte: 2 } })
    const previous = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["ABCDEF"], { status: "running" })],
    })
    const running = view(conversationId, { earlier: true, messages: [from("running")] })
    const held = absorbed(noTurns, previous, running)
    expect(held.turns.size).toBe(1)
    expect(absorbed(held, running, running)).toBe(held)
    const done = view(conversationId, { earlier: true, messages: [from("completed")] })
    const after = absorbed(held, running, done)
    expect(after.turns.size).toBe(0)
    expect(withEarlier(done, after).unread.heads).toEqual([1])
  })
  it("reads the fork of a chat whose own turns all fit but whose copied turns did not", () => {
    const fork = {
      handoffId: "f",
      kind: "fork" as const,
      atMs: 1,
      turns: [{ said: "x" }],
    }
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("a", 0, ["one"]), turn("b", 1, ["two"])],
      handoffs: [{ ...fork, turns: [] }],
    })
    const before = withEarlier(shown, noTurns)
    expect(before.unread.heads).toEqual([0])
    const read = nextRead(before, [0])
    expect(read).toEqual({ place: 0, before: { turnId: "a" } })
    const held = withPage(
      noTurns,
      { ...page([], false), handoffs: [fork] },
      shown,
      read?.end,
      read?.place,
    )
    if (!held) throw new Error("refused")
    const after = withEarlier(shown, held)
    expect(after.earlier).toBe(false)
    expect(after.handoffs).toEqual([fork])
  })

  it("gives up on a place no page can hold, saying the chat was cut", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("e", 4, ["five"])],
    })
    const asked = nextRead(withEarlier(shown, noTurns), [3])
    const held = withPage(
      noTurns,
      { ...page([], true), truncated: true },
      shown,
      asked?.end,
      asked?.place,
    )
    if (!held) throw new Error("refused")
    const after = withEarlier(shown, held)
    expect(after.unread.runs).toEqual([{ from: 0, to: 3 }])
    expect(after.truncated).toBe(true)
    expect(nextRead(after, [3])).toBeUndefined()
  })

  it("reads again a turn whose tool rows the frame before had to cut", () => {
    const tool = {
      turnId: "b",
      toolId: "t",
      title: "run",
      kind: "execute" as const,
      status: "completed",
      details: "[Output truncated]",
      input: "",
    }
    const previous = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["two"]), turn("c", 2, ["three"])],
      tools: [tool],
    })
    const next = view(conversationId, {
      earlier: true,
      messages: [turn("c", 2, ["three"])],
    })
    expect(absorbed(noTurns, previous, next).turns.size).toBe(0)
  })

  it("reads again a turn whose subagent steps the frame before had to cut", () => {
    const tool = {
      turnId: "b",
      toolId: "t",
      title: "Agent",
      kind: "other" as const,
      status: "completed",
      details: "",
      input: "",
      stepsCut: true,
    }
    const previous = view(conversationId, {
      earlier: true,
      messages: [turn("b", 1, ["two"]), turn("c", 2, ["three"])],
      tools: [tool],
    })
    const next = view(conversationId, {
      earlier: true,
      messages: [turn("c", 2, ["three"])],
    })
    const dropped = absorbed(noTurns, previous, next)
    expect(dropped.turns.size).toBe(0)
    const asked = nextRead(withEarlier(next, dropped), [1])
    expect(asked).toBeDefined()
    const reloaded = withPage(
      dropped,
      { ...page([turn("b", 1, ["two"])], true), tools: [tool] },
      next,
      asked?.end,
      asked?.place,
    )
    if (!reloaded) throw new Error("refused")
    expect(reloaded.turns.get(1)?.tools[0]?.stepsCut).toBe(true)
    expect(nextRead(withEarlier(next, reloaded), [1])).toBeUndefined()
  })

  it("takes a fresh whole copy of a held turn over the one held", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("e", 4, ["five"])],
    })
    const first = withPage(
      noTurns,
      page([turn("d", 3, ["fo"], { status: "cancelled" })], true),
      shown,
    )
    if (!first) throw new Error("refused")
    const again = withPage(
      first,
      page([turn("d", 3, ["four"], { status: "failed" })], true),
      shown,
    )
    expect(again?.turns.get(3)?.message.status).toBe("failed")
  })
  it("asks for a fork no page can hold once, then gives it up", () => {
    const shown = view(conversationId, {
      earlier: true,
      messages: [turn("a", 0, ["one"])],
    })
    const asked = nextRead(withEarlier(shown, noTurns), [0])
    const cut = { ...page([], false), truncated: true }
    const once = withPage(noTurns, cut, shown, asked?.end, asked?.place)
    if (!once) throw new Error("refused")
    expect(withEarlier(shown, once).unread.heads).toEqual([])
    const twice = withPage(once, cut, shown, asked?.end, asked?.place)
    if (!twice) throw new Error("refused")
    expect(sameEarlier(twice, once)).toBe(true)
  })

  it("lets go of a held head when the frame that showed the rest had to cut its rows", () => {
    const tool = {
      turnId: "b",
      toolId: "t",
      title: "run",
      kind: "execute" as const,
      status: "completed",
      details: "x",
      input: "",
    }
    const piece = turn("b", 5, ["bb", "cc"], {
      userText: "",
      startsAt: { part: 0, byte: 2 },
    })
    const previous = view(conversationId, {
      earlier: true,
      messages: [piece],
      tools: [tool],
    })
    const head = withPage(
      noTurns,
      page([turn("b", 5, ["aa"])], true),
      previous,
      startOf(piece),
      5,
    )
    if (!head) throw new Error("refused")
    expect(head.turns.size).toBe(1)
    const next = view(conversationId, {
      earlier: true,
      messages: [turn("c", 6, ["six"])],
    })
    const after = absorbed(head, previous, next)
    expect(after.turns.size).toBe(0)
    expect(withEarlier(next, after).unread.runs).toEqual([{ from: 0, to: 6 }])
  })

  it("joins the head of a running turn read up to the part its view starts at", () => {
    const piece = turn("b", 1, ["cc"], {
      userText: "",
      status: "running",
      startsAt: { part: 2, byte: 0 },
    })
    const shown = view(conversationId, { earlier: true, messages: [piece] })
    const asked = nextRead(withEarlier(shown, noTurns), [1])
    const read = withPage(
      noTurns,
      page([turn("b", 1, ["aa", "bb"], { status: "running" })], true),
      shown,
      asked?.end,
      asked?.place,
    )
    if (!read) throw new Error("refused")
    expect(said(withEarlier(shown, read).messages)).toEqual([
      ["b", "asked b", ["aa", "bb", "cc"]],
    ])
  })

  it("keeps the read start of a one-message running view with tools across absorbed(held, sameView, sameView)", () => {
    const tool = (toolId: string) => ({
      turnId: "b",
      toolId,
      title: `run ${toolId}`,
      kind: "execute" as const,
      status: "completed",
      details: "ok",
      input: "",
    })
    const toolPart = (offset: number, toolId: string) => ({
      offset,
      kind: "tool" as const,
      text: "",
      toolId,
      noticeId: "",
    })
    const piece: SessionMessage = {
      turnId: "b",
      turn: 5,
      userText: "",
      attachments: [],
      files: [],
      status: "running",
      startsAt: { part: 1, byte: 0 },
      parts: [toolPart(0, "t1")],
    }
    const sameView = view(conversationId, {
      earlier: true,
      messages: [piece],
      tools: [tool("t1")],
    })
    const asked = nextRead(withEarlier(sameView, noTurns), [5])
    expect(asked).toEqual({
      place: 5,
      before: startOf(piece),
      end: startOf(piece),
    })
    const headMessage: SessionMessage = {
      turnId: "b",
      turn: 5,
      userText: "asked b",
      attachments: [],
      files: [],
      status: "running",
      parts: [toolPart(0, "t0")],
    }
    const held = withPage(
      noTurns,
      {
        ...page([headMessage], true),
        tools: [tool("t0")],
      },
      sameView,
      asked?.end,
      asked?.place,
    )
    if (!held) throw new Error("refused")
    const reapplied = absorbed(held, sameView, sameView)
    expect(reapplied).toBe(held)
    const shown = withEarlier(sameView, reapplied)
    expect(shown.unread).toEqual({ runs: [{ from: 0, to: 5 }], heads: [] })
    expect(shown.messages[0]?.userText).toBe("asked b")
    expect(shown.messages[0]?.startsAt).toBeUndefined()
    expect(shown.tools.map((each) => each.toolId)).toEqual(["t0", "t1"])

    const later = view(conversationId, {
      earlier: true,
      messages: [{ ...piece, parts: [toolPart(0, "t1"), toolPart(1, "t2")] }],
      tools: [tool("t1"), tool("t2")],
    })
    const keptOnLater = absorbed(reapplied, sameView, later)
    expect(keptOnLater).toBe(reapplied)
    expect(withEarlier(later, keptOnLater).unread.heads).toEqual([])

    const shifted = view(conversationId, {
      earlier: true,
      messages: [{ ...piece, startsAt: { part: 2, byte: 0 } }],
      tools: [tool("t1")],
    })
    const droppedOnShift = absorbed(reapplied, sameView, shifted)
    expect(droppedOnShift.turns.size).toBe(0)
    expect(withEarlier(shifted, droppedOnShift).unread.heads).toEqual([5])
  })

  it("reports whether a read advanced past its requested unread point", () => {
    const piece = turn("b", 5, ["tail"], {
      userText: "",
      status: "running",
      startsAt: { part: 2, byte: 0 },
    })
    const shown = view(conversationId, { earlier: true, messages: [piece] })
    const before = withEarlier(shown, noTurns)
    const read = nextRead(before, [5])
    if (!read) throw new Error("expected head read")
    expect(readAdvanced(before, read)).toBe(false)

    const partialHead = withPage(
      noTurns,
      page(
        [
          turn("b", 5, ["mid"], {
            userText: "",
            status: "running",
            startsAt: { part: 1, byte: 0 },
          }),
        ],
        true,
      ),
      shown,
      read.end,
      read.place,
    )
    if (!partialHead) throw new Error("refused")
    expect(readAdvanced(withEarlier(shown, partialHead), read)).toBe(true)

    const fullHead = withPage(
      noTurns,
      page([turn("b", 5, ["p0", "p1"], { status: "running" })], true),
      shown,
      read.end,
      read.place,
    )
    if (!fullHead) throw new Error("refused")
    expect(readAdvanced(withEarlier(shown, fullHead), read)).toBe(true)
  })
})
