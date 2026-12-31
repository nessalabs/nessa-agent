import { expect, it } from "vitest"
import type { Service } from "./service"
import {
  looksAgain,
  newServiceList,
  serviceList,
  type ServiceList,
  type ServiceListEvent,
} from "./service-list"

const one = (run: number): Service => ({
  serviceId: "shop",
  name: "Shop",
  command: "pnpm dev",
  run,
  state: "running",
  leftOver: false,
  startedAtMs: 1,
})

const after = (events: readonly ServiceListEvent[], from: ServiceList = newServiceList) =>
  events.reduce(serviceList, from)

it("shows the answer to the last ask, in whatever order the answers come", () => {
  const asks: readonly ServiceListEvent[] = [
    { kind: "asked", ask: 1 },
    { kind: "asked", ask: 2 },
  ]
  const first: ServiceListEvent = { kind: "listed", ask: 1, services: [one(1)] }
  const second: ServiceListEvent = { kind: "listed", ask: 2, services: [one(2)] }
  const late: ServiceListEvent = { kind: "unread", ask: 1, why: "unanswered" }
  for (const answers of [
    [first, second],
    [second, first],
    [late, second],
    [second, late],
  ]) {
    const shown = after([...asks, ...answers])
    expect(shown.services).toEqual([one(2)])
    expect(shown.unread).toBeUndefined()
  }
})

it("keeps the list when a later read fails", () => {
  const shown = after([
    { kind: "asked", ask: 1 },
    { kind: "listed", ask: 1, services: [one(1)] },
    { kind: "asked", ask: 2 },
    { kind: "unread", ask: 2, why: "unanswered" },
  ])
  expect(shown.services).toEqual([one(1)])
  expect(shown.unread).toBe("unanswered")
})

it("holds one act for a service, and its refusal until the next act", () => {
  const listed = after([
    { kind: "asked", ask: 1 },
    { kind: "listed", ask: 1, services: [one(1)] },
    { kind: "acted", serviceId: "shop", act: "stop" },
    { kind: "acted", serviceId: "shop", act: "remove" },
  ])
  expect(listed.acts).toEqual({ shop: "stop" })
  const refused = after(
    [{ kind: "answered", serviceId: "shop", why: "still_runs" }],
    listed,
  )
  expect(refused.acts).toEqual({})
  expect(refused.refused).toEqual({ shop: { why: "still_runs", of: one(1) } })
  const again = after([{ kind: "acted", serviceId: "shop", act: "stop" }], refused)
  expect(again.refused).toEqual({})
})

it("forgets the refusal of a service that is gone", () => {
  const shown = after([
    { kind: "answered", serviceId: "shop", why: "gone" },
    { kind: "asked", ask: 1 },
    { kind: "listed", ask: 1, services: [] },
  ])
  expect(shown.refused).toEqual({})
})

it("drops a refusal once the service has moved on", () => {
  const refused = after([
    { kind: "asked", ask: 1 },
    { kind: "listed", ask: 1, services: [one(1)] },
    { kind: "acted", serviceId: "shop", act: "stop" },
    { kind: "answered", serviceId: "shop", why: "still_runs" },
    { kind: "asked", ask: 2 },
  ])
  const listed = (service: Service) =>
    after([{ kind: "listed", ask: 2, services: [service] }], refused).refused
  expect(Object.keys(listed(one(1)))).toEqual(["shop"])
  expect(listed({ ...one(1), state: "stopped" })).toEqual({})
  expect(listed(one(2))).toEqual({})
})

it("looks again only once it got no answer", () => {
  const asked = after([{ kind: "asked", ask: 1 }])
  expect(looksAgain(asked)).toBe(false)
  const unread = (why: "unanswered" | "denied") =>
    after([{ kind: "unread", ask: 1, why }], asked)
  expect(looksAgain(unread("unanswered"))).toBe(true)
  expect(looksAgain(unread("denied"))).toBe(false)
  expect(looksAgain(after([{ kind: "asked", ask: 2 }], unread("unanswered")))).toBe(false)
})
