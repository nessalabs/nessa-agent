import type { Left } from "@nessalabs/nessa-sync-web"
import { expect, it, vi } from "vitest"
import { clock, settle } from "../../testing/doc-window"
import { createCourier, FIRST_LOOK_AGAIN_MS, LOOK_AGAIN_MS } from "./courier"

const leftOf = (stream: string, key = "ana"): Left => ({
  scope: "gateway",
  stream,
  key,
  makers: ["gone"],
  unsent: 1,
  aside: 0,
})

it("[DOCWIRE-009|test|sent-without-opening-the-document] sends each document's typing once at a time, and looks again later", async () => {
  const time = clock()
  let left = [leftOf("trip"), leftOf("trip", "ben"), leftOf("plan")]
  const ends: (() => void)[] = []
  const send = vi.fn(() => new Promise<void>((resolve) => ends.push(resolve)))
  const courier = createCourier({
    left: async () => left,
    knows: () => true,
    send,
    after: time.after,
  })
  courier.look()
  await settle()
  const trip = { scope: "gateway", stream: "trip" }
  const plan = { scope: "gateway", stream: "plan" }
  expect(send.mock.calls).toEqual([[trip], [plan]])
  ends[0]?.()
  await settle()
  left = [leftOf("trip"), leftOf("plan")]
  await time.pass(LOOK_AGAIN_MS)
  expect(send.mock.calls.slice(2)).toEqual([[trip]])
  courier.look()
  expect(time.waiting()).toBe(1)
})

it("[DOCWIRE-009|test|looks-again-soon] looks again soon after it starts, since a window that just closed can still count as there", async () => {
  const time = clock()
  const left = vi.fn(async () => [])
  createCourier({ left, knows: () => true, send: vi.fn(), after: time.after }).look()
  await time.pass(FIRST_LOOK_AGAIN_MS)
  expect(left).toHaveBeenCalledTimes(2)
  for (let minute = 0; minute < 60; minute += 1) await time.pass(60_000)
  expect(left.mock.calls.length).toBeGreaterThan(10)
  expect(left.mock.calls.length).toBeLessThan(20)
})

it("[DOCWIRE-009|test|disk-fails] looks again when the disk can't be read", async () => {
  const error = vi.spyOn(console, "error").mockImplementation(() => {})
  const time = clock()
  const left = vi.fn(async () => Promise.reject(new Error("no disk")))
  createCourier({ left, knows: () => true, send: vi.fn(), after: time.after }).look()
  await time.pass(LOOK_AGAIN_MS)
  expect(left).toHaveBeenCalledTimes(2)
  expect(error).toHaveBeenCalledTimes(2)
  error.mockRestore()
})

it("[DOCWIRE-009|test|gateway-removed] leaves alone what was typed on a gateway that is not set up here, until it is again", async () => {
  const time = clock()
  const send = vi.fn(async () => {})
  let isThere = false
  const left = async () => [leftOf("trip")]
  createCourier({ left, knows: () => isThere, send, after: time.after }).look()
  await time.pass(FIRST_LOOK_AGAIN_MS)
  expect(send).not.toHaveBeenCalled()
  isThere = true
  await time.pass(LOOK_AGAIN_MS)
  expect(send).toHaveBeenCalledTimes(1)
})
