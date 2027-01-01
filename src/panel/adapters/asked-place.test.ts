import { beforeEach, expect, it, vi } from "vitest"
import type { ScreenAsk, ScreenField } from "@nessa/client/internal"
import type { Drawn, ScreenCard } from "../application/screen-card"
import type { OnScreen, Spot } from "../model/card"
import { readWritten, type Mark, type TextChange } from "../../sketch"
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
  const settles = vi.fn((): boolean | Promise<boolean> => true)
  const client: ScreenClient = {
    window: {
      answerScreen: async (answer) => {
        answers.push(answer)
        return { settled: await settles() }
      },
    },
    on(event: string, handler: (event: never) => void) {
      handlers.set(event, handler)
      return () => void handlers.delete(event)
    },
  }
  return {
    client,
    answers,
    settles,
    handlers,
    ask: (turnId: string, action: ScreenAsk["action"]) =>
      handlers.get("window.screenAsked")?.({
        commandId: 7,
        turnId,
        action,
      } as never),
    end: (turnId: string, askId?: string, isTaken?: boolean) =>
      handlers.get("window.screenEnded")?.({ turnId, askId, isTaken } as never),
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
    open: vi.fn(async (): Promise<{ app: string; near: Spot } | null> => ({
      app: "Notes",
      near: { x: 8, y: 9 },
    })),
    look: vi.fn(async () => new Blob(["picture"], { type: "image/jpeg" })),
    isOneScreen: vi.fn(async () => true),
    safe: vi.fn(async (): Promise<Area | null> => null),
    carry: vi.fn(async () => {}),
    over: vi.fn(async () => {}),
    read: vi.fn(async () => ({ outcome: "read" as const, field })),
    type: vi.fn(async () => ({ outcome: "typed" as const, field })),
    click: vi.fn(async (): Promise<ClickAnswer> => ({ ...clickedNow, found })),
    clickEnded: vi.fn(async (): Promise<ClickEnd> => clickedNow),
    resizeText: vi.fn(async (_: TextChange) => {}),
  }) satisfies ScreenHost

const held = { app: "Mail", near: { x: 4, y: 5 }, chat: "chat", isPictured: true }

const picture = {
  digest: `sha256:${"a".repeat(64)}`,
  mediaType: "image/jpeg",
  size: 7,
} as const
const keep = vi.fn(async (_chat: string, _picture: Blob) => picture)

type Area = { from: Spot; to: Spot }

const card = () => ({
  shown: vi.fn((): OnScreen | null => null),
  looked: vi.fn(),
  said: vi.fn(async (): Promise<Drawn> => "shown"),
  wrote: vi.fn(async (..._: Parameters<ScreenCard["wrote"]>): Promise<Drawn> => "shown"),
  ended: vi.fn(async (..._: Parameters<ScreenCard["ended"]>) => {}),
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
  const place = askedPlace(session, mac, card(), keep)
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
  const place = askedPlace(session, mac, shown, keep)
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
  const place = askedPlace(session, mac, card(), keep)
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
  const place = askedPlace(session, mac, card(), keep)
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
  const place = askedPlace(session, host(), shown, keep)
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

it("[ONSCREEN-037|test|says-marks-are-missing] says so when the line shows without its marks", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  shown.said.mockResolvedValue("moved")
  const place = askedPlace(session, host(), shown, keep)
  await place.begin(3, "turn", held)
  const corner = { x: 1, y: 2 }
  const marks = [{ kind: "box" as const, from: corner, to: { x: 30, y: 40 } }]
  gateway.ask("turn", { kind: "show", text: "Here", marks })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
  expect(gateway.answers).toEqual([{ commandId: 7, outcome: "refused", code: "moved" }])
})

it("[ONSCREEN-025|test|shows-the-board] hands the station sign on as it came", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  await askedPlace(session, host(), shown, keep).begin(3, "turn", held)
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
  const place = askedPlace(session, mac, shown, keep)
  await place.begin(3, "turn", held)
  gateway.end("turn", "question")
  gateway.end("another", "question")
  const from = { turn: "turn", near: held.near }
  expect(shown.ended).toHaveBeenCalledExactlyOnceWith(
    from,
    { askId: "question" },
    expect.any(Function),
  )
  expect(mac.over).not.toHaveBeenCalled()
  expect(await place.carry("turn", "answer")).toEqual({
    screen: { app: "Mail", reach: "all" },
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
  await askedPlace(session, mac, shown, keep).begin(3, "turn", held)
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
    await askedPlace(session, mac, shown, keep).begin(3, "turn", held)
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

it("[ONSCREEN-033|test|point-after-a-look] a message from the panel points only in a picture it has taken", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const shown = card()
  const place = askedPlace(session, mac, shown, keep)
  expect(await place.open("turn", "chat")).toEqual({ app: "Notes", reach: "point" })
  const at = { x: 1, y: 2 }
  const marks = [{ kind: "circle", from: at, to: { x: 9, y: 9 } }] as const
  gateway.ask("turn", { kind: "show", text: "Here", at })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
  gateway.ask("turn", { kind: "show", text: "Here", marks: [...marks] })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  const lookFirst = { commandId: 7, outcome: "refused", code: "look_first" }
  expect(gateway.answers).toEqual([lookFirst, lookFirst])
  expect(shown.said).not.toHaveBeenCalled()
  gateway.ask("turn", { kind: "look" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(3))
  expect(gateway.answers[2]).toEqual({ commandId: 7, outcome: "looked", picture })
  expect(mac.look).toHaveBeenCalledExactlyOnceWith("turn", { x: 8, y: 9 })
  expect(shown.looked).toHaveBeenCalledExactlyOnceWith("turn")
  expect(keep).toHaveBeenLastCalledWith("chat", expect.any(Blob))
  gateway.ask("turn", { kind: "show", text: "Here", at })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(4))
  expect(shown.said).toHaveBeenCalledExactlyOnceWith(
    { turn: "turn", near: { x: 8, y: 9 } },
    { text: "Here", at },
  )
  expect(await place.carry("turn", "answer")).toEqual({
    screen: { app: "Notes", reach: "point" },
    chat: "chat",
  })
})

it("[ONSCREEN-033|test|says-why-not] says why there is no picture, and points at nothing then", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const place = askedPlace(session, mac, card(), keep)
  await place.open("turn", "chat")
  const looks: [() => void, string][] = [
    [() => mac.look.mockRejectedValueOnce("not-allowed"), "not_allowed"],
    [() => mac.look.mockRejectedValueOnce("failed"), "not_pictured"],
    [() => mac.look.mockRejectedValueOnce("over"), "over"],
    [() => keep.mockRejectedValueOnce(new Error("offline")), "not_pictured"],
  ]
  for (const [fails, code] of looks) {
    fails()
    gateway.answers.length = 0
    gateway.ask("turn", { kind: "look" })
    await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
    expect(gateway.answers).toEqual([{ commandId: 7, outcome: "refused", code }])
  }
  gateway.ask("turn", { kind: "show", text: "Here", at: { x: 1, y: 2 } })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  expect(gateway.answers[1]).toMatchObject({ code: "look_first" })
  mac.open.mockResolvedValue(null)
  expect(await place.open("another", "chat")).toBeNull()
})

it("[ONSCREEN-033|test|newest-picture-only] a look that fails leaves nothing to point in, and a hold without a picture has none", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const shown = card()
  const place = askedPlace(session, mac, shown, keep)
  const points = async (outcome: string) => {
    gateway.answers.length = 0
    gateway.ask("turn", { kind: "show", text: "Here", at: { x: 1, y: 2 } })
    await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
    expect(gateway.answers[0]).toMatchObject(
      outcome === "shown" ? { outcome } : { outcome: "refused", code: outcome },
    )
  }
  await place.begin(3, "turn", { ...held, isPictured: false })
  await points("look_first")
  await place.begin(4, "turn", held)
  await points("shown")
  mac.look.mockRejectedValueOnce("failed")
  gateway.ask("turn", { kind: "look" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  await points("look_first")
})

it("[ONSCREEN-033|test|over-before-kept] a picture of a turn that ended meanwhile is not uploaded, and one that was is told to the gateway", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const place = askedPlace(session, mac, card(), keep)
  const opened = await place.open("turn", "chat")
  expect(await place.open("turn", "chat")).toEqual(opened)
  expect(mac.open).toHaveBeenCalledOnce()
  keep.mockClear()
  mac.look.mockImplementationOnce(async () => {
    await place.over("turn")
    return new Blob()
  })
  gateway.ask("turn", { kind: "look" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
  expect(gateway.answers[0]).toMatchObject({ outcome: "refused", code: "over" })
  expect(keep).not.toHaveBeenCalled()
  await place.open("asked", "chat")
  mac.safe.mockImplementationOnce(async () => {
    await place.over("asked")
    return null
  })
  gateway.ask("asked", { kind: "look" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  expect(gateway.answers[1]).toMatchObject({ outcome: "refused", code: "over" })
  expect(keep).not.toHaveBeenCalled()
  await place.open("next", "chat")
  keep.mockImplementationOnce(async () => {
    await place.over("next")
    return picture
  })
  gateway.ask("next", { kind: "look" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(3))
  expect(gateway.answers[2]).toMatchObject({ outcome: "looked", picture })
})

it("[ONSCREEN-039|test|lost-while-asking] a turn whose connection drops while the screens are compared is over", async () => {
  current = fakeClient().client
  const shown = card()
  const mac = host()
  const place = askedPlace(session, mac, shown, keep)
  shown.shown.mockReturnValue({ near: { x: 1, y: 1 }, text: "Here", at: { x: 2, y: 2 } })
  mac.isOneScreen.mockImplementationOnce(async () => {
    current = null
    listener()
    return true
  })
  expect(await place.open("turn", "chat")).toBeNull()
  expect(mac.over).toHaveBeenCalledExactlyOnceWith("turn")
})

it("[ONSCREEN-033|test|only-a-picture-it-got] a picture that comes too late for the agent, after a retry failed, leaves nothing to point in", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const place = askedPlace(session, mac, card(), keep)
  await place.open("turn", "chat")
  let upload = (_: typeof picture) => {}
  keep.mockImplementationOnce(() => new Promise((done) => void (upload = done)))
  gateway.ask("turn", { kind: "look" })
  await vi.waitFor(() => expect(mac.look).toHaveBeenCalledOnce())
  mac.look.mockRejectedValueOnce("failed")
  gateway.ask("turn", { kind: "look" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
  gateway.settles.mockReturnValueOnce(false)
  upload(picture)
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
  expect(gateway.answers[1]).toMatchObject({ outcome: "looked", picture })
  gateway.ask("turn", { kind: "show", text: "Here", at: { x: 1, y: 2 } })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(3))
  expect(gateway.answers[2]).toMatchObject({ code: "look_first" })
})

it("[ONSCREEN-033|test|word-on-its-way] a card that comes before the gateway's word on its picture waits for that word", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const place = askedPlace(session, host(), card(), keep)
  for (const [turn, isHandedOn, expected] of [
    ["one", true, { outcome: "shown" }],
    ["two", false, { outcome: "refused", code: "look_first" }],
  ] as const) {
    gateway.answers.length = 0
    await place.open(turn, "chat")
    let settle = (_: boolean) => {}
    gateway.settles.mockReturnValueOnce(new Promise((done) => void (settle = done)))
    gateway.ask(turn, { kind: "look" })
    await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
    gateway.ask(turn, { kind: "show", text: "Here", at: { x: 1, y: 2 } })
    await new Promise((done) => setTimeout(done, 0))
    expect(gateway.answers).toHaveLength(1)
    settle(isHandedOn)
    await vi.waitFor(() => expect(gateway.answers).toHaveLength(2))
    expect(gateway.answers[1]).toMatchObject(expected)
  }
})

it("[ONSCREEN-038|test|safe-with-each-look] the agent gets the part that is free of the panel with its picture, and without it when it is not known", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const place = askedPlace(session, mac, card(), keep)
  await place.open("turn", "chat")
  const safe = { from: { x: 0, y: 40 }, to: { x: 700, y: 930 } }
  const looks: [() => void, object][] = [
    [() => mac.safe.mockResolvedValueOnce(safe), { ...picture, safe }],
    [() => mac.safe.mockResolvedValueOnce(null), picture],
    [() => mac.safe.mockRejectedValueOnce(new Error("gone")), picture],
  ]
  for (const [answers, told] of looks) {
    answers()
    gateway.answers.length = 0
    gateway.ask("turn", { kind: "look" })
    await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
    expect(gateway.answers).toEqual([{ commandId: 7, outcome: "looked", picture: told }])
  }
})

it("[ONSCREEN-038|test|says-on-panel] the agent hears why nothing points, and which of the two it was", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  const place = askedPlace(session, host(), shown, keep)
  await place.begin(3, "turn", held)
  for (const code of ["moved", "on_panel"] as const) {
    shown.said.mockResolvedValueOnce(code)
    gateway.answers.length = 0
    gateway.ask("turn", { kind: "show", text: "Here", at: { x: 1, y: 2 } })
    await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
    expect(gateway.answers).toEqual([{ commandId: 7, outcome: "refused", code }])
  }
})

it("[ONSCREEN-039|test|shown-with-the-message] a message says what is on the screen as it is sent, and a retry says the same", async () => {
  current = fakeClient().client
  const shown = card()
  const mac = host()
  const place = askedPlace(session, mac, shown, keep)
  const box = { text: "This one sends it.", at: { x: 820, y: 140 } }
  const near = { x: 1, y: 1 }
  shown.shown.mockReturnValue({ near, ...box })
  const sent = { app: "Notes", reach: "point", shown: box }
  expect(await place.open("turn", "chat")).toEqual(sent)
  expect(await place.open("turn", "chat")).toEqual(sent)
  const asked = { text: "Which one?", body: "question" } as const
  shown.shown.mockReturnValue({ near, ...asked })
  expect(await place.carry("turn", "answer")).toEqual({
    screen: { app: "Notes", reach: "point", shown: asked },
    chat: "chat",
  })
  expect(mac.isOneScreen).toHaveBeenCalledExactlyOnceWith(near, { x: 8, y: 9 })
  shown.shown.mockReturnValue(null)
  expect(await place.open("bare", "chat")).toEqual({ app: "Notes", reach: "point" })
})

it("[ONSCREEN-039|test|another-screen] spots on another screen than the message are left out, and so are those nobody can place", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => {})
  current = fakeClient().client
  const shown = card()
  const mac = host()
  const place = askedPlace(session, mac, shown, keep)
  const at = { x: 820, y: 140 }
  const marks: Mark[] = [{ kind: "box", from: at, to: { x: 900, y: 200 } }]
  shown.shown.mockReturnValue({ near: { x: 1, y: 1 }, text: "Here", at, marks })
  mac.isOneScreen.mockResolvedValueOnce(false)
  const bare = { app: "Notes", reach: "point", shown: { text: "Here" } }
  expect(await place.open("one", "chat")).toEqual(bare)
  mac.isOneScreen.mockRejectedValueOnce(new Error("gone"))
  expect(await place.open("two", "chat")).toEqual(bare)
  expect(await place.shownBy({ x: 2, y: 2 })).toEqual({ text: "Here", at, marks })
})

const near = { x: 4, y: 5 }
const block = (id: string, lines: string, isOver = true) => ({
  id,
  written: readWritten(lines, isOver),
  isOver,
})

it("[ONSCREEN-041|test|only-its-turns] shows what is written for a turn of its own, in order, and nothing for any other", async () => {
  current = fakeClient().client
  const shown = card()
  const place = askedPlace(session, host(), shown, keep)
  place.wrote("other", block("other:0", "say No."))
  await place.begin(3, "turn", held)
  expect(place.turns()).toEqual(["turn"])
  place.wrote("turn", block("turn:0", "say Here it", false))
  place.wrote("turn", block("turn:0", "say Here it is.\npoint 1,2\nbox 1,1 2,2"))
  place.wrote("turn", block("turn:1", "sign Uptown"))
  place.wrote("turn", block("turn:2", "sign Uptown\nstop Q #FCCC0A | 96 St"))
  await vi.waitFor(() => expect(shown.wrote).toHaveBeenCalledTimes(3))
  const from = { turn: "turn", near }
  const trips = { title: "Uptown", rows: [expect.objectContaining({ line: "Q" })] }
  expect(shown.wrote.mock.calls).toEqual([
    [from, "turn:0", { text: "Here" }, false],
    [
      from,
      "turn:0",
      { text: "Here it is.", at: { x: 1, y: 2 }, marks: [expect.anything()] },
      true,
    ],
    [
      from,
      "turn:2",
      expect.objectContaining({ trips: expect.objectContaining(trips) }),
      true,
    ],
  ])
})

it("[ONSCREEN-041|test|draws-only-in-a-picture] draws and points only once the agent has a picture, and says so with the next message", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  const place = askedPlace(session, host(), shown, keep)
  const from = { turn: "turn", near: { x: 8, y: 9 } }
  await place.open("turn", "chat")
  place.wrote("turn", block("turn:0", "say Here.\nline 1,1 2,2\npoint 1,1"))
  place.wrote("turn", block("turn:1", "line 1,1 2,2"))
  await vi.waitFor(() =>
    expect(shown.wrote.mock.calls).toEqual([[from, "turn:0", { text: "Here." }, true]]),
  )
  gateway.ask("turn", { kind: "look" })
  await vi.waitFor(() => expect(gateway.answers).toHaveLength(1))
  place.wrote("turn", block("turn:2", "line 1,1 2,2"))
  await vi.waitFor(() => expect(shown.wrote).toHaveBeenCalledTimes(2))
  expect(shown.wrote.mock.lastCall?.[2].marks).toHaveLength(1)
  await Promise.resolve()
  const none =
    "Nothing was drawn or pointed at: there was no picture yet. Call look_at_screen first."
  expect((await place.open("next", "chat"))?.missed).toEqual([none])
  expect((await place.open("next", "chat"))?.missed).toEqual([none])
  expect(await place.open("later", "chat")).not.toHaveProperty("missed")
})

it("[ONSCREEN-040|test|told-what-it-missed] the chat's next message names the lines that were skipped and why nothing was drawn", async () => {
  current = fakeClient().client
  const shown = card()
  const place = askedPlace(session, host(), shown, keep)
  await place.begin(3, "first", held)
  place.wrote("first", block("first:0", "dance"))
  await place.begin(3, "turn", held)
  shown.wrote.mockResolvedValueOnce("moved")
  place.wrote("turn", block("turn:0", "line 1,1 2,2\n", false))
  place.wrote("turn", block("turn:0", "line 1,1 2,2\nbox 1,1 1,1"))
  const long = `say ${"a".repeat(500)}`
  place.wrote("turn", block("turn:1", ["sing", long, "jump", "run", "fly"].join("\n")))
  await vi.waitFor(() => expect(shown.wrote).toHaveBeenCalledTimes(2))
  await new Promise((done) => setTimeout(done))
  expect(await place.open("elsewhere", "other")).not.toHaveProperty("missed")
  const { missed } = await place.begin(3, "next", held)
  expect(missed).toEqual([
    "Nothing was drawn or pointed at: something else is at those spots now.",
    "box 1,1 1,1",
    "sing",
    long.slice(0, 120),
    "jump",
  ])
})

it("[ONSCREEN-048|test|asked-once] a change of the text size is made once, before the card shows, and the agent hears when it failed", async () => {
  current = fakeClient().client
  const shown = card()
  const mac = host()
  const place = askedPlace(session, mac, shown, keep)
  await place.begin(3, "turn", held)
  place.wrote("turn", block("turn:0", "text larger\n", false))
  place.wrote("turn", block("turn:0", "text larger\nsay Is", false))
  place.wrote("turn", block("turn:0", "text larger\nsay Is this better?"))
  await vi.waitFor(() => expect(shown.wrote).toHaveBeenCalledTimes(1))
  expect(mac.resizeText).toHaveBeenCalledExactlyOnceWith("larger")
  expect(mac.resizeText).toHaveBeenCalledBefore(shown.wrote)

  shown.wrote.mockRejectedValueOnce(new Error("no window"))
  place.wrote("turn", block("turn:3", "text smaller\nsay A", false))
  place.wrote("turn", block("turn:3", "text smaller\nsay A b c", false))
  await vi.waitFor(() => expect(shown.wrote).toHaveBeenCalledTimes(2))
  expect(mac.resizeText).toHaveBeenCalledTimes(2)

  mac.resizeText.mockRejectedValueOnce(new Error("no room"))
  place.wrote("turn", block("turn:4", "text 16\n", false))
  place.wrote("turn", block("turn:4", "text 16\ntext 19"))

  await vi.waitFor(() => expect(mac.resizeText).toHaveBeenCalledTimes(4))
  mac.resizeText.mockRejectedValueOnce(new Error("no room"))
  place.wrote("turn", block("turn:1", "text 28\n", false))
  place.wrote("turn", block("turn:1", "text 28\nsay There."))
  await vi.waitFor(() => expect(shown.wrote).toHaveBeenCalledTimes(3))
  expect(mac.resizeText).toHaveBeenLastCalledWith(28)
  await new Promise((done) => setTimeout(done))
  const { missed } = await place.begin(3, "next", held)
  expect(missed).toEqual(["The size of the words on their cards stayed as it was."])
})

it("[ONSCREEN-041|test|end-waits-for-the-words] the end of a turn waits for the words that are still on their way", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  let arrive = () => {}
  const caughtUp = vi.fn(() => new Promise<void>((done) => (arrive = done)))
  const place = askedPlace(session, host(), shown, keep, caughtUp)
  await place.begin(3, "turn", held)
  gateway.end("turn")
  const all = vi.fn()
  void shown.ended.mock.lastCall?.[2]?.().then(all)
  expect(caughtUp).toHaveBeenCalledWith("turn")
  place.wrote("turn", block("turn:0", "say Last words."))
  await new Promise((done) => setTimeout(done))
  expect(all).not.toHaveBeenCalled()
  arrive()
  await vi.waitFor(() => expect(all).toHaveBeenCalledOnce())
  expect(shown.wrote).toHaveBeenCalledOnce()
})

it("[ONSCREEN-041|test|taken-shows-nothing] a turn that lost the screen shows nothing more, at once", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  const place = askedPlace(session, host(), shown, keep, () => new Promise(() => {}))
  await place.begin(3, "turn", held)
  place.wrote("turn", block("turn:0", "say On its way."))
  gateway.end("turn", undefined, true)
  expect(shown.ended).toHaveBeenCalledExactlyOnceWith(
    { turn: "turn", near },
    { askId: undefined, isTaken: true },
  )
  expect(place.turns()).toEqual([])
  place.wrote("turn", block("turn:1", "say Too late."))
  await new Promise((done) => setTimeout(done))
  expect(shown.wrote).not.toHaveBeenCalled()
})

it("[ONSCREEN-041|test|same-picture] a block that began in a picture goes on in it while the agent takes another", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const shown = card()
  const mac = host()
  mac.look.mockReturnValue(new Promise(() => {}))
  const place = askedPlace(session, mac, shown, keep)
  await place.begin(3, "turn", held)
  place.wrote("turn", block("turn:0", "line 1,1 2,2\n", false))
  await vi.waitFor(() => expect(shown.wrote).toHaveBeenCalledOnce())
  gateway.ask("turn", { kind: "look" })
  place.wrote("turn", block("turn:0", "line 1,1 2,2\nbox 1,1 2,2"))
  await vi.waitFor(() => expect(shown.wrote).toHaveBeenCalledTimes(2))
  expect(shown.wrote.mock.lastCall?.[2].marks).toHaveLength(2)
})

it("[ONSCREEN-040|test|told-once] a line that did not show is told once, and again when that message was not taken", async () => {
  current = fakeClient().client
  const place = askedPlace(session, host(), card(), keep)
  await place.begin(3, "turn", held)
  place.wrote("turn", block("turn:0", "dance\n", false))
  await new Promise((done) => setTimeout(done))
  const told = async (from: string, to: string) =>
    (await place.carry(from, to))?.screen.missed
  expect(await told("turn", "answer")).toEqual(["dance"])
  expect(await told("answer", "turn")).toBeUndefined()
  expect(await told("turn", "again")).toEqual(["dance"])
  await place.begin(3, "turn", held)
  place.wrote("turn", block("turn:0", "dance\njump"))
  await new Promise((done) => setTimeout(done))
  expect((await place.begin(3, "next", held)).missed).toEqual(["jump"])
})
