import { expect, it, vi } from "vitest"
import { NessaRpcError, type LiveFeeds } from "@nessa/client/internal"
import { gatewaySimulators, type SimulatorsClient } from "./simulators"

function gateway(simulators: Record<string, unknown>) {
  const close = vi.fn()
  const open = vi.fn((_ticket: string, _reading: Parameters<LiveFeeds["open"]>[1]) => ({
    close,
  }))
  const client = { simulators, live: { open } } as unknown as SimulatorsClient
  let ids = 0
  const source = gatewaySimulators(
    async () => client,
    () => `id-${++ids}`,
  )
  return { source, open, close }
}

const refusal = (code: string, details?: object) => new NessaRpcError(code, code, details)

it("[SIMVIEW-004|test|start-failed] tells a refusal, a failure with its words, and a lost answer apart", async () => {
  const start = vi.fn()
  const { source } = gateway({ start })
  start.mockRejectedValueOnce(refusal("not_allowed"))
  expect(await source.start("17")).toEqual({ ok: false, why: "denied" })
  start.mockRejectedValueOnce(refusal("simulator_failed", { reason: "No memory" }))
  expect(await source.start("17")).toEqual({
    ok: false,
    why: "failed",
    words: "No memory",
  })
  start.mockRejectedValueOnce(new Error("lost"))
  expect(await source.start("17")).toEqual({ ok: false, why: "unanswered" })
  start.mockResolvedValueOnce({})
  expect(await source.start("17")).toEqual({ ok: true, value: undefined })
  expect(start.mock.lastCall).toEqual([{ simulatorId: "17" }, { requestId: "id-4" }])
})

it("[SIMVIEW-006|test|drawn,closed] draws what the feed brings, and never opens one that was closed first", async () => {
  const watch = vi.fn(async () => ({ ticket: "t" }))
  const { source, open, close } = gateway({ watch })
  const reader = { draw: vi.fn(async () => {}), ended: vi.fn() }
  const early = source.watch("17", reader)
  early.close()
  await vi.waitFor(() => expect(watch).toHaveBeenCalledTimes(1))
  await Promise.resolve()
  expect(open).not.toHaveBeenCalled()
  const picture = source.watch("17", reader)
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1))
  const reading = open.mock.calls[0]?.[1]
  await reading?.packet?.(Uint8Array.of(4, 7))
  await reading?.packet?.(Uint8Array.of(99, 7))
  expect(reader.draw.mock.calls).toEqual([[{ kind: "still", bytes: Uint8Array.of(7) }]])
  reading?.ended?.("not_allowed")
  expect(reader.ended).toHaveBeenLastCalledWith("denied")
  picture.close()
  expect(close).toHaveBeenCalledTimes(1)
})

it("[SIMVIEW-006|test|gives-up] a watch that is refused ends the picture", async () => {
  const watch = vi.fn(async () => Promise.reject(refusal("not_allowed")))
  const { source } = gateway({ watch })
  const ended = vi.fn()
  source.watch("17", { draw: async () => {}, ended })
  await vi.waitFor(() => expect(ended).toHaveBeenCalledWith("denied"))
})

it("[SIMVIEW-007|test|follows] tells each step of a finger, and says apart that touch is switched off", async () => {
  const touch = vi.fn(async () => ({}))
  const { source } = gateway({ touch })
  const finger = {
    kind: "touch",
    touchId: "one",
    step: 3,
    at: { x: 1, y: 2 },
    isLifted: true,
  } as const
  await source.input("17", finger)
  expect(touch).toHaveBeenCalledExactlyOnceWith(
    { simulatorId: "17", touchId: "one", step: 3, spot: { x: 1, y: 2 }, lifted: true },
    { requestId: "id-1" },
  )
  touch.mockRejectedValueOnce(refusal("simulator_touch_off"))
  expect(await source.input("17", finger)).toEqual({ ok: false, why: "touchOff" })
})

it("[SIMVIEW-007|test|by-keys] typed letters are pressed as keys, and pasted text is pasted", async () => {
  const type = vi.fn(async () => ({}))
  const { source } = gateway({ type })
  await source.input("17", { kind: "type", text: "hi" })
  await source.input("17", { kind: "paste", text: "héllo" })
  expect(type.mock.calls).toEqual([
    [{ simulatorId: "17", text: "hi", byKeys: true }, { requestId: "id-1" }],
    [{ simulatorId: "17", text: "héllo" }, { requestId: "id-2" }],
  ])
})

it("[SIMVIEW-014|test|asks] asks the phone to fold and to turn", async () => {
  const fold = vi.fn(async () => ({}))
  const turn = vi.fn(async () => ({}))
  const { source } = gateway({ fold, turn })
  await source.input("duo", { kind: "fold", degrees: 130 })
  await source.input("duo", { kind: "turn", to: "landscape_left" })
  expect(fold.mock.lastCall).toEqual([
    { simulatorId: "duo", degrees: 130 },
    { requestId: "id-1" },
  ])
  expect(turn.mock.lastCall).toEqual([
    { simulatorId: "duo", orientation: "landscape_left" },
    { requestId: "id-2" },
  ])
})

it("[SIMVIEW-023|test|unread] asks what is on the screen", async () => {
  const items = [
    { elementId: "e1", role: "button", enabled: true, x: 1, y: 2, width: 3, height: 4 },
  ]
  const getScreen = vi.fn(async () => ({ items, complete: false }))
  const { source } = gateway({ getScreen })
  expect(await source.things("17")).toMatchObject({
    ok: true,
    value: { items, complete: false },
  })
  expect(getScreen).toHaveBeenCalledWith({ simulatorId: "17" })
  getScreen.mockRejectedValueOnce(refusal("simulator_failed", { reason: "No answer" }))
  expect(await source.things("17")).toMatchObject({ ok: false, why: "failed" })
})

it("[SIMVIEW-018|test|set] asks for the look and sets the part that changed", async () => {
  const getLook = vi.fn(async () => ({ appearance: "dark", textSize: "small" }))
  const setLook = vi.fn(async () => ({}))
  const { source } = gateway({ getLook, setLook })
  expect(await source.look("17")).toEqual({
    ok: true,
    value: { appearance: "dark", textSize: "small" },
  })
  await source.setLook("17", { appearance: "light" })
  expect(setLook.mock.lastCall).toEqual([
    { simulatorId: "17", appearance: "light" },
    { requestId: "id-1" },
  ])
})
