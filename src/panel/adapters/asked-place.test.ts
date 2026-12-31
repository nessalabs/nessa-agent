import { beforeEach, expect, it, vi } from "vitest"
import type { ScreenAsk, ScreenField } from "@nessa/client/internal"
import type { TurnEnd } from "../application/screen-card"
import type { HeldTurn } from "../model/card"
import {
  askedPlace,
  type ClickAnswer,
  type ClickEnd,
  type ScreenClient,
  type ScreenHost,
} from "./asked-place"

const field: ScreenField = {
  app: "Mail",
  reading: 1,
  before: "See you ",
  selected: "",
  after: "",
  isCut: false,
  lines: "several",
}

function fakeClient() {
  const handlers = new Map<string, (event: never) => void>()
  const answers: unknown[] = []
  const client: ScreenClient = {
    window: { answerScreen: async (answer) => void answers.push(answer) },
    on(event: string, handler: (event: never) => void) {
      handlers.set(event, handler)
      return () => void handlers.delete(event)
    },
  }
  return {
    client,
    answers,
    handlers,
    ask: (turnId: string, action: ScreenAsk["action"]) =>
      handlers.get("window.screenAsked")?.({
        commandId: 7,
        turnId,
        action,
      } as never),
    end: (turnId: string, askId?: string) =>
      handlers.get("window.screenEnded")?.({ turnId, askId } as never),
  }
}

let current: ScreenClient | null
let listener = () => {}
const session = {
  get: () => current,
  subscribe: (next: () => void) => {
    listener = next
    return () => void (listener = () => {})
  },
}

const clickedNow = { outcome: "clicked", by: "nessa" } as const
const found = { name: "Send now", kind: "changes" } as const

const host = () =>
  ({
    begin: vi.fn(async () => {}),
    carry: vi.fn(async () => {}),
    over: vi.fn(async () => {}),
    read: vi.fn(async () => ({ outcome: "read" as const, field })),
    type: vi.fn(async () => ({ outcome: "typed" as const, field })),
    click: vi.fn(async (): Promise<ClickAnswer> => ({ ...clickedNow, found })),
    clickEnded: vi.fn(async (): Promise<ClickEnd> => clickedNow),
  }) satisfies ScreenHost

const held = { app: "Mail", near: { x: 4, y: 5 }, chat: "chat" }

const card = () => ({
  said: vi.fn(async () => {}),
  ended: vi.fn(async (_from: HeldTurn, _end?: TurnEnd) => {}),
  lost: vi.fn(),
  clickOver: vi.fn(),
})

beforeEach(() => {
  current = null
})

it("[ONSCREEN-008|test|asks-the-host] answers the agent with what the host found", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const place = askedPlace(session, mac, card())
  await place.begin(3, "turn", held)
  gateway.ask("turn", { kind: "read" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
  gateway.ask("turn", { kind: "type", text: "at six", reading: 1 })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  expect(gateway.answers).toEqual([
    { commandId: 7, outcome: "read", field },
    { commandId: 7, outcome: "typed", field },
  ])
  expect(mac.type).toHaveBeenCalledWith("turn", { text: "at six", reading: 1 })
})

it("[ONSCREEN-008|test|only-its-turns] touches nothing for a turn it did not begin or that is over", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const shown = card()
  const place = askedPlace(session, mac, shown)
  await place.begin(3, "turn", held)
  gateway.end("turn")
  expect(shown.ended).toHaveBeenCalledTimes(1)
  await place.over("turn")
  gateway.ask("turn", { kind: "read" })
  gateway.ask("another", { kind: "read" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  expect(gateway.answers).toEqual([
    { commandId: 7, outcome: "refused", code: "over" },
    { commandId: 7, outcome: "refused", code: "over" },
  ])
  expect(mac.read).not.toHaveBeenCalled()
  expect(mac.over).toHaveBeenCalledExactlyOnceWith("turn")
})

it("[ONSCREEN-008|test|connection-ends] lets every field go when the connection is another one", async () => {
  const before = fakeClient()
  const after = fakeClient()
  current = before.client
  const mac = host()
  const place = askedPlace(session, mac, card())
  await place.begin(3, "turn", held)
  current = after.client
  listener()
  await vi.waitFor(() => expect(mac.over).toHaveBeenCalledExactlyOnceWith("turn"))
  expect(before.handlers.size).toBe(0)
  expect(after.handlers.size).toBe(2)
})

it("[ONSCREEN-003|test|lost-answer] is unsure when the host does not say whether it typed", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  mac.type.mockRejectedValue(new Error("gone"))
  mac.read.mockRejectedValue(new Error("gone"))
  const place = askedPlace(session, mac, card())
  await place.begin(3, "turn", held)
  gateway.ask("turn", { kind: "type", text: "at six", reading: 1 })
  gateway.ask("turn", { kind: "read" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  expect(gateway.answers).toContainEqual({ commandId: 7, outcome: "unsure" })
  expect(gateway.answers).toContainEqual({
    commandId: 7,
    outcome: "refused",
    code: "app_silent",
  })
})

it("[ONSCREEN-010|test|shows-a-line] shows what the agent said for its own turn, and says when it could not", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  const place = askedPlace(session, host(), shown)
  await place.begin(3, "turn", held)
  gateway.ask("turn", { kind: "show", text: "Here", at: { x: 1, y: 2 } })
  gateway.ask("another", { kind: "show", text: "Not mine" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  expect(gateway.answers).toContainEqual({ commandId: 7, outcome: "shown" })
  expect(gateway.answers).toContainEqual({
    commandId: 7,
    outcome: "refused",
    code: "over",
  })
  const from = { turn: "turn", near: held.near }
  expect(shown.said).toHaveBeenCalledExactlyOnceWith(from, {
    text: "Here",
    at: { x: 1, y: 2 },
  })
  shown.said.mockRejectedValue(new Error("no window"))
  gateway.ask("turn", { kind: "show", text: "Again", copy: "Hi" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(3))
  expect(gateway.answers.at(-1)).toEqual({ commandId: 7, outcome: "unsure" })
})

it("[ONSCREEN-025|test|shows-the-board] hands the station sign on as it came", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  await askedPlace(session, host(), shown).begin(3, "turn", held)
  const trips = {
    title: "To Atlantic Av",
    rows: [{ line: "2", color: "#ee352e", text: "Times Sq" }],
    source: "mta.info",
  }
  gateway.ask("turn", { kind: "show", text: "Take the 2", trips })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
  const from = { turn: "turn", near: held.near }
  expect(shown.said).toHaveBeenCalledExactlyOnceWith(from, { text: "Take the 2", trips })
})

it("[ONSCREEN-012|test|carries-the-field] moves a turn's field once, and lets it go under its new name", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const shown = card()
  const place = askedPlace(session, mac, shown)
  await place.begin(3, "turn", held)
  gateway.end("turn", "question")
  gateway.end("another", "question")
  const from = { turn: "turn", near: held.near }
  expect(shown.ended).toHaveBeenCalledExactlyOnceWith(from, { askId: "question" })
  expect(mac.over).not.toHaveBeenCalled()
  expect(await place.carry("turn", "answer")).toEqual({
    app: "Mail",
    chat: "chat",
  })
  expect(await place.carry("turn", "answer")).toBeNull()
  expect(mac.carry).toHaveBeenCalledExactlyOnceWith("turn", "answer")
  await place.over("turn")
  expect(mac.over).not.toHaveBeenCalled()
  await place.over("answer")
  expect(mac.over).toHaveBeenCalledExactlyOnceWith("answer")
})

const click: ScreenAsk["action"] = {
  kind: "click",
  at: { x: 1, y: 2 },
  name: "Send",
  reason: "You asked me to send it.",
  clickKind: "asked",
}

it("[ONSCREEN-031|test|clicks-at-once] tells the agent what was clicked, with no card", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const shown = card()
  await askedPlace(session, mac, shown).begin(3, "turn", held)
  gateway.ask("turn", click)
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
  expect(mac.click).toHaveBeenCalledExactlyOnceWith("turn", {
    near: held.near,
    at: click.at,
    name: "Send",
    kind: "asked",
  })
  expect(gateway.answers).toEqual([
    { commandId: 7, outcome: "clicked", click: { ...found, by: "nessa" } },
  ])
  expect(shown.said).not.toHaveBeenCalled()
  mac.click.mockResolvedValue({ outcome: "refused", code: "nothing_there", found: null })
  gateway.ask("turn", click)
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  expect(gateway.answers[1]).toEqual({
    commandId: 7,
    outcome: "refused",
    code: "nothing_there",
  })
})

it("[ONSCREEN-031|test|waits-for-the-person] shows the real name with the reason until the click is over", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  for (const [end, told] of [
    [
      { outcome: "clicked", by: "person" },
      { outcome: "clicked", click: { ...found, by: "person" } },
    ],
    [
      { outcome: "unsure", by: "time" },
      { outcome: "unsure", click: { ...found, by: "time" } },
    ],
    [
      { outcome: "refused", code: "stopped" },
      { outcome: "refused", code: "stopped", click: found },
    ],
    [null, { outcome: "unsure" }],
  ] satisfies [ClickEnd | null, object][]) {
    const gateway = fakeClient()
    current = gateway.client
    const mac = host()
    const shown = card()
    let ended = (_: ClickEnd | null) => {}
    mac.click.mockResolvedValue({ outcome: "waits", click: 4, found })
    mac.clickEnded.mockReturnValue(
      new Promise((done, failed) => {
        ended = (how) => (how ? done(how) : failed(new Error("gone")))
      }),
    )
    shown.said.mockRejectedValue(new Error("no window"))
    await askedPlace(session, mac, shown).begin(3, "turn", held)
    gateway.ask("turn", click)
    await vi.waitFor(() => expect(shown.said).toHaveBeenCalledTimes(1))
    expect(shown.said).toHaveBeenCalledWith(
      { turn: "turn", near: held.near },
      {
        text: click.reason,
        at: click.at,
        click: { click: 4, app: "Mail", name: "Send now", counts: false },
      },
    )
    expect(gateway.answers).toEqual([])
    expect(shown.clickOver).not.toHaveBeenCalled()
    ended(end)
    await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
    expect(gateway.answers[0]).toEqual({ commandId: 7, ...told })
    expect(shown.clickOver).toHaveBeenCalledExactlyOnceWith(4)
  }
})
