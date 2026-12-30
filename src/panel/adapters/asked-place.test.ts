import { beforeEach, expect, it, vi } from "vitest"
import type { ScreenAsk, ScreenField } from "@nessa/client/internal"
import { askedPlace, type ScreenClient, type ScreenHost } from "./asked-place"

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
    ask: (executionId: string, action: ScreenAsk["action"]) =>
      handlers.get("window.screenAsked")?.({
        commandId: 7,
        executionId,
        action,
      } as never),
    end: (executionId: string) =>
      handlers.get("window.screenEnded")?.({ executionId } as never),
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

const host = () =>
  ({
    begin: vi.fn(async () => {}),
    over: vi.fn(async () => {}),
    read: vi.fn(async () => ({ outcome: "read" as const, field })),
    type: vi.fn(async () => ({ outcome: "typed" as const, field })),
  }) satisfies ScreenHost

beforeEach(() => {
  current = null
})

it("[ONSCREEN-008|test|asks-the-host] answers the agent with what the host found", async () => {
  const gateway = fakeClient()
  current = gateway.client
  const mac = host()
  const place = askedPlace(session, mac)
  await place.begin(3, "turn")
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
  const place = askedPlace(session, mac)
  await place.begin(3, "turn")
  gateway.end("turn")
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
  const place = askedPlace(session, mac)
  await place.begin(3, "turn")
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
  const place = askedPlace(session, mac)
  await place.begin(3, "turn")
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
