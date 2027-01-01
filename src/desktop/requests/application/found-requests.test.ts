import { expect, it, vi } from "vitest"
import { sampleRequests } from "../adapters/sample-requests"
import { foundRequests } from "./found-requests"
import type { PortsOf } from "./ports"

const late = async () => ({ ok: false, why: "busy" }) as const

it("[APITEST-009|test|service-that-answers] keeps what a chat has while one of the two can't be asked", async () => {
  const files = sampleRequests([])
  let find = files.find
  let ports: Awaited<ReturnType<PortsOf>> = [5173]
  const { chat } = foundRequests({ ...files, find: (id) => find(id) }, async () => ports)
  const { look, snapshot } = chat("a")
  const has = async () => (await look(), snapshot())
  find = late
  expect(await has()).toBe(true)
  ports = undefined
  find = files.find
  expect(await has()).toBe(true)
  ports = []
  find = late
  expect(await has()).toBe(true)
  find = files.find
  expect(await has()).toBe(false)
  ports = undefined
  expect(await has()).toBe(false)
})

it("sends nothing, and says so, when the code that checks a request did not load", async () => {
  vi.doMock("./sendable", () => {
    throw new Error("did not load")
  })
  const send = vi.fn()
  const { ask } = foundRequests({ ...sampleRequests([]), send }, undefined)
  const text = { method: "GET", address: "localhost:3000", headers: "", body: "" }
  const told = await ask("a", "p", { ask: 1, about: "send", id: "r", text })
  vi.doUnmock("./sendable")
  expect(told).toEqual({
    told: "not_answered",
    refused: { why: "unanswered", mayHaveArrived: false },
  })
  expect(send).not.toHaveBeenCalled()
})
