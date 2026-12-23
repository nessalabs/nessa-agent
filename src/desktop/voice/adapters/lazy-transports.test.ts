import type { VoiceCall } from "@nessa/client/internal"
import { afterEach, expect, it, vi } from "vitest"
import { TransportRefused, type RealtimeConnection } from "../application/ports"
import { loadedOnCall } from "./lazy-transports"

const call = {} as VoiceCall

afterEach(() => void vi.restoreAllMocks())

it("connects through the transport it loaded, with the call and its signal", async () => {
  const connection = {} as RealtimeConnection
  const connect = vi.fn(async () => connection)
  const { signal } = new AbortController()
  const transport = loadedOnCall(async () => ({ connect }))
  expect(await transport.connect(call, signal)).toBe(connection)
  expect(connect).toHaveBeenCalledWith(call, signal)
})

it("says how to go on when the transport did not load", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {})
  const transport = loadedOnCall(() => Promise.reject(new TypeError("Failed to fetch")))
  const refused = await transport
    .connect(call, new AbortController().signal)
    .catch((error: unknown) => error)
  expect(refused).toBeInstanceOf(TransportRefused)
  expect((refused as TransportRefused).sentence).toContain("Reopen Nessa")
})
