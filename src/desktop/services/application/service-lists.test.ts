import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { sampleServices, sampleServicesList } from "../testing"
import type { ServicesSource } from "./ports"
import { serviceListOf } from "./service-lists"

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

const [, shop] = sampleServicesList
const settled = () => vi.advanceTimersByTimeAsync(0)

function counted(list?: ServicesSource["list"]) {
  const source = sampleServices()
  if (list) source.list = list
  return { source, list: vi.spyOn(source, "list"), act: vi.spyOn(source, "act") }
}

it("[SERVICES-010|test|one-list-for-a-chat] is read once for all who show it", async () => {
  const { source, list } = counted()
  const owner = serviceListOf(source, "chat")
  expect(serviceListOf(source, "chat")).toBe(owner)
  expect(serviceListOf(source, "other")).not.toBe(owner)
  owner.watch(() => {})
  owner.watch(() => {})
  owner.follow("1")
  owner.follow("1")
  await settled()
  expect(list).toHaveBeenCalledOnce()
  owner.follow("2")
  await settled()
  expect(list).toHaveBeenCalledTimes(2)
})

it("[SERVICES-010|test|one-act-at-a-time] does one thing to a service at a time", async () => {
  const { source, act } = counted()
  const owner = serviceListOf(source, "chat")
  owner.watch(() => {})
  owner.follow("1")
  await settled()
  const id = shop?.serviceId ?? ""
  await Promise.all([owner.act(id, "stop"), owner.act(id, "stop")])
  expect(act).toHaveBeenCalledOnce()
  expect(owner.now().acts).toEqual({})
})

it("forgets what it read once nobody shows it, and asks no more", async () => {
  const { source, list } = counted(async () => ({ ok: false, why: "unanswered" }))
  const owner = serviceListOf(source, "chat")
  const leave = owner.watch(() => {})
  owner.follow("1")
  await vi.advanceTimersByTimeAsync(3_000)
  expect(list).toHaveBeenCalledTimes(2)
  leave()
  await vi.advanceTimersByTimeAsync(9_000)
  expect(list).toHaveBeenCalledTimes(2)
  expect(owner.now().services).toBeUndefined()
})

it("ignores an answer that comes after everyone left", async () => {
  const owner = serviceListOf(sampleServices(), "chat")
  const leave = owner.watch(() => {})
  owner.follow("1")
  leave()
  await settled()
  expect(owner.now().services).toBeUndefined()
})
