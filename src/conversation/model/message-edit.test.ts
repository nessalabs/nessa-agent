import { describe, expect, it } from "vitest"
import { viewBounds } from "@nessa/client/internal"
import type { AgentView } from "./agent-view"
import {
  afterView,
  arrived,
  messageOn as messageWithin,
  pressed,
  typed,
  wordsOf,
  type MessageEdit,
} from "./message-edit"

const most = viewBounds.messageCharacters
const messageOn = (on: AgentView, edit: MessageEdit | undefined) =>
  messageWithin(on, edit, most)

const view = (more: Partial<AgentView> = {}): AgentView => ({
  viewId: "a".repeat(32),
  version: "1.0",
  state: "open",
  kind: "message",
  message: { to: "Mia", text: "first" },
  fallback: "A message is ready.",
  ...more,
})

type Flight = { version: string; words?: string; shown: string; turnId: string }
type World = {
  gateway: AgentView
  seen: AgentView
  edit?: MessageEdit
  flight?: Flight
  answer?: "taken" | "refused"
  mineTaken?: string
  presses: number
  told?: string
  mine: "none" | "typed" | "sent"
  lost: boolean
  gone: boolean
}

const at = (value: AgentView) => Number(value.version.split(".")[0])
const words = (value: AgentView) => value.words ?? value.message?.text
const next = (value: AgentView, more: Partial<AgentView>): AgentView => ({
  ...value,
  state: "open",
  version: `${at(value) + 1}.0`,
  ...more,
})

function arriving(world: World): World {
  const { edit, mineTaken, mine } = world
  if (!edit || mineTaken === undefined) return world
  const settled = arrived(edit, mineTaken)
  return settled === edit
    ? world
    : { ...world, edit: settled, mine: mine === "typed" ? "sent" : mine }
}

function steps(world: World): World[] {
  const { gateway, seen, edit, flight, answer, presses } = world
  const found: World[] = []
  if (seen.state === "open" && !flight) {
    const shown = messageOn(seen, edit)
    if (edit?.sentFrom === undefined) {
      for (const text of ["mine", "more"])
        found.push({
          ...world,
          edit: typed(seen, edit, text),
          mine: "typed",
          gone: false,
        })
      if (presses < 2) {
        const turnId = `turn-${presses}`
        found.push({
          ...world,
          presses: presses + 1,
          edit: edit && pressed(seen, edit, turnId),
          flight: {
            version: seen.version,
            words: shown.words,
            shown: shown.text,
            turnId,
          },
        })
      }
    }
    if (shown.edited) found.push({ ...world, edit: undefined, mine: "none", gone: false })
  }
  if (flight && !answer) {
    const takes = gateway.state === "open" && gateway.version === flight.version
    found.push({
      ...world,
      answer: takes ? "taken" : "refused",
      ...(takes
        ? {
            told: flight.shown,
            mineTaken: flight.turnId,
            gone: edit !== undefined,
            gateway: { ...gateway, state: "answered" as const, words: flight.words },
          }
        : {}),
    })
  }
  if (flight && answer) {
    const heard = { ...world, flight: undefined, answer: undefined }
    found.push(answer === "taken" ? arriving(heard) : heard)
    found.push({ ...heard, lost: true })
  }
  if (seen !== gateway) {
    const heard = arriving(world)
    const kept = afterView(gateway, heard.edit)
    found.push({
      ...heard,
      seen: gateway,
      edit: kept,
      mine: kept || heard.mine !== "typed" ? heard.mine : "none",
    })
  }
  if (gateway.state === "open")
    found.push({
      ...world,
      told: "other",
      gateway: { ...gateway, state: "answered", words: "other" },
    })
  if (gateway.state !== "ended") {
    if (at(gateway) < 3 && gateway.message?.text === "first")
      found.push({
        ...world,
        told: undefined,
        gateway: next(gateway, {
          message: { to: "Mia", text: "second" },
          words: undefined,
        }),
      })
    if (at(gateway) < 3 && gateway.state === "answered")
      found.push({ ...world, gateway: next(gateway, {}) })
    found.push({ ...world, gateway: { ...gateway, state: "ended" } })
  }
  return found
}

function everyWorld(): World[] {
  const first = view()
  const waiting: World[] = [
    { gateway: first, seen: first, mine: "none", presses: 0, lost: false, gone: false },
  ]
  const key = (world: World) =>
    JSON.stringify([
      { ...world, seen: undefined },
      world.seen === world.gateway,
      world.seen,
    ])
  const known = new Map(waiting.map((world) => [key(world), world]))
  for (const world of waiting)
    for (const found of steps(world))
      if (!known.has(key(found))) {
        known.set(key(found), found)
        waiting.push(found)
      }
  return waiting
}

describe("every order in which typing, presses and changes can meet", () => {
  const worlds = everyWorld()

  it("reaches typing that was sent, refused and overtaken", () => {
    expect(worlds.length).toBeGreaterThan(300)
    expect(
      worlds.some(({ mine, answer }) => mine === "typed" && answer === "refused"),
    ).toBe(true)
    expect(worlds.some(({ mine, lost }) => mine === "sent" && lost)).toBe(true)
    expect(worlds.some(({ seen, edit }) => messageOn(seen, edit).changedUnder)).toBe(true)
  })

  it("sends exactly what the card showed (CHATVIEW-017)", () => {
    for (const { gateway, told } of worlds)
      if (told !== undefined) expect(words(gateway)).toBe(told)
  })

  it("keeps typing until it is sent, taken back or the card ends (CHATVIEW-018)", () => {
    for (const { mine, seen, edit, gateway, gone } of worlds) {
      const shown = messageOn(seen, edit)
      if (mine === "typed" && seen.state !== "ended")
        expect(["mine", "more"]).toContain(shown.text)
      if (mine === "sent" && edit) expect(shown.edited).toBe(false)
      if (seen === gateway && gone) expect(shown.edited).toBe(false)
    }
  })
})

it("keeps a space or a line being typed, whatever arrives meanwhile (CHATVIEW-018)", () => {
  const edit = typed(view(), undefined, "first ")
  expect(afterView(view(), edit)).toBe(edit)
  const pressedAt = edit && pressed(view(), edit, "turn-0")
  expect(afterView(view({ state: "answered" }), pressedAt)).toBeUndefined()
})

it("says nothing changed when the agent's own words are typed again (CHATVIEW-018)", () => {
  const edit = typed(view(), undefined, "firs")
  expect(messageOn(view(), edit)).toMatchObject({ edited: true, words: "firs" })
  expect(typed(view(), edit, "first")).toBeUndefined()
})

it("sends the agent's own words as no change, also over words sent before (CHATVIEW-017)", () => {
  const reopened = view({ version: "2.0", words: "mine" })
  expect(messageOn(reopened, undefined).words).toBe("mine")
  const back = typed(reopened, undefined, "first")
  expect(messageOn(reopened, back)).toMatchObject({ edited: true, text: "first" })
  expect(messageOn(reopened, back)).not.toHaveProperty("words")
})

it("shows the sent words until the card's next state arrives (CHATVIEW-017)", () => {
  const edit = typed(view(), undefined, "mine")
  const held = edit && arrived(pressed(view(), edit, "turn-0"), "turn-0")
  expect(messageOn(view(), held)).toMatchObject({ text: "mine", edited: false })
  expect(messageOn(view(), held).sendable).toBe(false)
  const changed = view({ version: "2.0", message: { to: "Mia", text: "second" } })
  expect(messageOn(changed, held).text).toBe("second")
  expect(afterView(changed, held)).toBeUndefined()
})

it("sends only words the gateway takes (CHATVIEW-019)", () => {
  expect(wordsOf(" one\r\ntwo\u0007\tthree \n")).toBe("one\ntwo\tthree")
  const says = (text: string) => messageOn(view(), typed(view(), undefined, text))
  expect(says("  \n").sendable).toBe(false)
  expect(says("é".repeat(most)).sendable).toBe(true)
  expect(says("é".repeat(most + 1)).sendable).toBe(false)
})
