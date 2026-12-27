import { describe, expect, it } from "vitest"
import type { ChatPlace } from "./chat-place"
import {
  handoffsRow,
  mayHandOff,
  noteOn,
  openedOrShut,
  signedOut,
  standing,
  takesMessages,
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

  it("[HANDOVER-018|test|quiet-until-something-is-there] it is there only while something is handed over or waits, and counts only what waits", () => {
    expect(handoffsRow(signedOut, {}, false)).toEqual({ isShown: false, waiting: 0 })
    expect(handoffsRow(signedOut, {}, true).isShown).toBe(true)
    expect(handoffsRow({ ...signedOut, items: [ask] }, {}, false)).toEqual({
      isShown: true,
      waiting: 1,
    })
    expect(handoffsRow(signedOut, { c1: handover("asked") }, false)).toEqual({
      isShown: true,
      waiting: 0,
    })
    const open = handover("here", { side: "received" })
    expect(handoffsRow(signedOut, { c1: open }, false).isShown).toBe(false)
  })
})
