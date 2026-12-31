import { expect, it } from "vitest"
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
