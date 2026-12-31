import { Refusal } from "@nessa/client/internal"
import { expect, it } from "vitest"
import type { ReminderPicture } from "../model/reminders"
import {
  followedGateways,
  gatewayReminders,
  type RemindersClient,
} from "./gateway-reminders"

const settle = () => new Promise<void>((done) => setTimeout(done))
const refusal = (applied: "no" | "unknown") =>
  new Refusal("reminders.set", "reminders_full", applied, { message: "", listed: true })

it("[CHATREMIND-003|test|follows-each-gateway-it-can-reach] follows every gateway again after a break, and leaves one that is gone", async () => {
  let gateways = ["home", "box"]
  let changed = () => {}
  const again: (() => void)[] = []
  const begun: string[] = []
  const left: string[] = []
  const told: [string, ReminderPicture | null][] = []
  const clientOf = async (gatewayId: string) => {
    begun.push(gatewayId)
    if (gatewayId === "box" && begun.length < 4) throw new Error("not reached")
    return {
      window: {
        followReminders: async function* ({ signal }: { signal: AbortSignal }) {
          const items = [{ sessionId: "a", untilMs: 5 }, { sessionId: "b" }]
          yield { changes: [{ revision: 1, items }] }
          await new Promise<void>((done) =>
            signal.addEventListener("abort", () => done()),
          )
          left.push(gatewayId)
        },
      },
    } as unknown as RemindersClient
  }
  const port = gatewayReminders({
    gateways: () => gateways,
    onGateways: (listener) => {
      changed = listener
      return () => {}
    },
    clientOf,
    after: (_, run) => {
      again.push(run)
      return () => {}
    },
    retryMs: 1,
  })
  port.follow({ told: (gatewayId, picture) => told.push([gatewayId, picture]) })
  await settle()
  const items = new Map([
    ["a", 5],
    ["b", null],
  ])
  expect(told).toEqual([["home", { revision: 1, items }]])
  again.pop()?.()
  await settle()
  again.pop()?.()
  await settle()
  expect(begun).toEqual(["home", "box", "box", "box"])
  expect(told.at(-1)).toEqual(["box", { revision: 1, items }])
  gateways = ["home"]
  changed()
  await settle()
  expect(told.at(-1)).toEqual(["box", null])
  expect(left).toEqual(["box"])
  expect(again).toEqual([])
})

it("[CHATREMIND-002|test|only-a-sure-no-is-a-refusal] tells a refusal from an answer it cannot be sure of", async () => {
  const calls: unknown[] = []
  let fails: unknown
  const change = async (params: unknown, { requestId }: { requestId: string }) => {
    calls.push([params, requestId])
    if (fails) throw fails
    return { revision: 4 }
  }
  const port = gatewayReminders({
    gateways: () => [],
    onGateways: () => () => {},
    clientOf: async () =>
      ({
        window: { setReminder: change, deleteReminder: change },
      }) as unknown as RemindersClient,
    after: () => () => {},
    retryMs: 1,
  })
  const ask = { requestId: "1", gatewayId: "home", rawId: "a" }
  const set = (until: number | null) =>
    port.change({ ...ask, change: { kind: "set", until } })
  expect(await set(5)).toEqual({ kind: "changed", revision: 4 })
  await set(null)
  await port.change({ ...ask, change: { kind: "clear" } })
  expect(calls).toEqual([
    [{ sessionId: "a", untilMs: 5 }, "1"],
    [{ sessionId: "a" }, "1"],
    [{ sessionId: "a" }, "1"],
  ])
  fails = refusal("no")
  expect(await set(5)).toEqual({ kind: "refused", code: "reminders_full" })
  for (fails of [refusal("unknown"), new Error("gone")])
    expect(await set(5)).toEqual({ kind: "unknown" })
})

it("[CHATREMIND-003|test|a-lost-connection-is-not-gone] keeps following a gateway whose connection is lost", () => {
  const box = { gatewayId: "box", isLocal: false, status: "disconnected" }
  const own = { gatewayId: "own", isLocal: true, status: "connected" }
  expect(followedGateways("home", [own, box])).toEqual(["home", "box"])
})
