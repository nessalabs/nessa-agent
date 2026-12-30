import { expect, it, vi } from "vitest"
import { gatewayServices, type ServicesClient } from "./services"

const chat = "far:chat-1"
const runsOn = () => ({ gatewayId: "far", rawId: "chat-1" })

function over(calls: Record<string, unknown>) {
  const connected = vi.fn(async () => ({ window: calls }) as unknown as ServicesClient)
  return { connected, source: gatewayServices(connected, { runsOn }, () => "once") }
}

it("asks the gateway that the chat runs on", async () => {
  const listServices = vi.fn(async () => ({ items: [] }))
  const { connected, source } = over({ listServices })
  expect(await source.list(chat)).toEqual({ ok: true, value: [] })
  expect(connected).toHaveBeenCalledWith("far")
  expect(listServices).toHaveBeenCalledWith({ sessionId: "chat-1" })
})

it("sends each act as its own call", async () => {
  const [startService, stopService, removeService] = [vi.fn(), vi.fn(), vi.fn()]
  const { source } = over({ startService, stopService, removeService })
  const sent = { requestId: "once", sessionId: "chat-1", serviceId: "shop" }
  for (const [act, call] of [
    ["start", startService],
    ["stop", stopService],
    ["remove", removeService],
  ] as const) {
    expect(await source.act(chat, "shop", act)).toEqual({ ok: true, value: undefined })
    expect(call).toHaveBeenCalledExactlyOnceWith(sent)
  }
})

it("answers that nothing came when the gateway can't be reached", async () => {
  const source = gatewayServices(
    () => Promise.reject(new Error("offline")),
    { runsOn },
    () => "once",
  )
  expect(await source.list(chat)).toEqual({ ok: false, why: "unanswered" })
  expect(await source.log(chat, "shop")).toEqual({ ok: false, why: "unanswered" })
})
