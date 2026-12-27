import { describe, expect, it } from "vitest"
import type { ChatPlace } from "./chat-place"
import {
  handoffsIn,
  isHandedTo,
  isWishDone,
  mayHandOff,
  noteOn,
  openedOrShut,
  signedOut,
  standing,
  takesMessages,
  toldAs,
  usernameTyped,
  wishFor,
  type Handover,
  type HandoverStage,
} from "./handover"

const stages: readonly HandoverStage[] = [
  "asked",
  "theirs",
  "returning",
  "arriving",
  "here",
  "over",
]
const handover = (stage: HandoverStage, said: Partial<Handover> = {}): Handover => ({
  sessionId: "c1",
  side: "given",
  stage,
  username: "alex",
  trouble: null,
  told: null,
  ...said,
})

describe("who may write in a chat that is handed over", () => {
  it("[HANDOVER-016|test|only-an-open-chat-takes-messages] only a chat that isn’t handed over, or a received one that is open, takes messages", () => {
    expect(takesMessages(undefined)).toBe(true)
    expect(stages.filter((stage) => takesMessages(handover(stage)))).toEqual(["here"])
  })

  it("reads the workspace again only when a chat opened or shut", () => {
    const before = { c1: handover("arriving") }
    expect(openedOrShut(before, [handover("here")])).toBe(true)
    expect(openedOrShut({ c1: handover("asked") }, [handover("theirs")])).toBe(false)
    expect(openedOrShut({ c1: handover("theirs") }, [])).toBe(true)
  })
})

describe("what is offered", () => {
  const chat = {
    isSignedIn: true,
    isOwnHere: true,
    isInProject: true,
    isMoving: false,
    place: undefined,
    handover: undefined,
  } as const

  it("[HANDOVER-017|test|offered-only-where-it-can-apply] Hand off is offered only for one’s own chat in a project, here, not moving and not handed over, while signed in", () => {
    const works: readonly ChatPlace["work"][] = ["here", "going", "there", "returning"]
    expect(mayHandOff(chat)).toBe(true)
    expect(works.filter((work) => mayHandOff({ ...chat, place: { work } }))).toEqual([
      "here",
    ])
    for (const no of [
      { isSignedIn: false },
      { isOwnHere: false },
      { isInProject: false },
      { isMoving: true },
      ...stages.map((stage) => ({ handover: handover(stage) })),
    ])
      expect(mayHandOff({ ...chat, ...no })).toBe(false)
  })

  it("[HANDOVER-017|test|one-step-for-each-state] each state offers the one step its owner can take", () => {
    const steps = (side: Handover["side"], told: string | null = null) =>
      Object.fromEntries(
        stages.map((stage) => [stage, wishFor({ side, stage, told })] as const),
      )
    expect(steps("given")).toMatchObject({
      asked: "cancel",
      theirs: "take_back",
      returning: null,
    })
    expect(steps("given", "alex’s copy can’t be opened").returning).toBe("take_back")
    expect(steps("received")).toMatchObject({
      arriving: null,
      here: "hand_back",
      returning: null,
      over: null,
    })
    expect(steps("received", "why").returning).toBe(null)
  })
})

describe("what is said", () => {
  it("says where the chat stands, by the other person’s name", () => {
    expect(
      (["asked", "theirs", "returning"] as const).map((at) => standing(handover(at))),
    ).toEqual(["Waiting for alex", "Handed off to alex", "Coming back…"])
    expect(
      (["arriving", "here", "returning", "over"] as const).map((at) =>
        standing(handover(at, { side: "received" })),
      ),
    ).toEqual(["Opening…", "From alex", "Going back to alex…", "Handed back to alex"])
  })

  it("says what was told once: in place of the standing when it is over, under it otherwise", () => {
    const over = handover("over", { told: "alex took this chat back" })
    expect(standing(over)).toBe("alex took this chat back.")
    expect(noteOn(over, undefined)).toBe(undefined)
    const returning = handover("returning", { told: "it can’t be opened" })
    expect(noteOn(returning, undefined)).toBe("It can’t be opened.")
    expect(noteOn({ ...returning, trouble: "no network" }, undefined)).toBe("No network.")
    expect(noteOn(returning, "Try again.")).toBe("Try again.")
  })

  it("reads a username however it was typed", () => {
    expect(usernameTyped("  @alex ")).toBe("alex")
    expect(usernameTyped("  ")).toBe("")
  })
})

describe("the Handoffs row", () => {
  const ask = {
    invitationId: "i1",
    username: "maya",
    title: null,
    bytes: 1,
    askedAtMs: 0,
  }

  const everywhere = () => true

  it("[HANDOVER-018|test|received-and-sent-in-one-place] what waits, what arrives and what was given are three lists, and an open chat is in none", () => {
    const arriving = handover("arriving", { sessionId: "c2", side: "received" })
    const open = handover("here", { sessionId: "c3", side: "received" })
    const lists = handoffsIn(
      { ...signedOut, items: [ask] },
      { c1: handover("asked"), c2: arriving, c3: open },
      everywhere,
    )
    expect(lists).toEqual({
      asks: [ask],
      arriving: [arriving],
      given: [handover("asked")],
    })
  })

  it("[HANDOVER-018|test|each-project-lists-its-own] a chat of another project isn’t listed, and an invitation is listed in each", () => {
    const lists = handoffsIn(
      { ...signedOut, items: [ask] },
      { c1: handover("asked") },
      ({ sessionId }) => sessionId !== "c1",
    )
    expect(lists).toEqual({ asks: [ask], arriving: [], given: [] })
  })
})

describe("whether a step without an answer was done", () => {
  it("only by what that step leads to", () => {
    expect(isWishDone("cancel", undefined)).toBe(true)
    expect(isWishDone("cancel", handover("returning"))).toBe(true)
    expect(isWishDone("cancel", handover("theirs"))).toBe(false)
    expect(isWishDone("take_back", undefined)).toBe(true)
    expect(isWishDone("take_back", handover("returning"))).toBe(true)
    expect(isWishDone("take_back", handover("returning", { told: "lost" }))).toBe(false)
    expect(isWishDone("take_back", handover("theirs"))).toBe(false)
    const received = (stage: HandoverStage) => handover(stage, { side: "received" })
    expect(isWishDone("hand_back", received("returning"))).toBe(true)
    expect(isWishDone("hand_back", received("over"))).toBe(true)
    expect(isWishDone("hand_back", received("here"))).toBe(false)
    expect(isWishDone("hand_back", undefined)).toBe(false)
  })

  it("a handoff only when it went to the person who was named", () => {
    expect(isHandedTo("@Alex ", handover("asked", { username: "alex" }))).toBe(true)
    expect(isHandedTo("alex", handover("asked", { username: "maya" }))).toBe(false)
    expect(isHandedTo("alex", undefined)).toBe(false)
  })
})

describe("what is said about a step", () => {
  it("names the person only where the sentence begins with the whole username", () => {
    expect(toldAs("alex took this chat back", "alex")).toBe("alex took this chat back.")
    expect(toldAs("nobody is called al", "no")).toBe("Nobody is called al.")
    expect(toldAs("that chat is gone", "")).toBe("That chat is gone.")
  })

  it("a chat that didn’t come back isn’t said to be coming", () => {
    expect(standing(handover("returning"))).toBe("Coming back…")
    expect(standing(handover("returning", { told: "it was lost" }))).toBe(
      "Didn’t come back",
    )
  })
})
