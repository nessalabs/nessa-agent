// @vitest-environment jsdom
import { expect, it } from "vitest"
import { fakeGateway, gatewayConversationIds, row } from "./fake-gateway"
import { gatewaySource, type GatewayClock } from "./gateway-source"
import type { WaitingReview } from "./review-notices"

const clock: GatewayClock = { now: () => 1_000_000, after: () => () => {} }
const flush = async () => {
  for (let i = 0; i < 50; i++) await Promise.resolve()
}

const ring = { viewId: "0123456789abcdef0123456789abcdef", label: "Tea", dueAtMs: 5 }

it("tells of a timer that rang once, and takes it back when it is put away (CHATVIEW-016)", async () => {
  const chat = Object.values(gatewayConversationIds)[0] as string
  const gateway = fakeGateway()
  const told: (readonly WaitingReview[])[] = []
  gateway.rows.set(chat, row(chat, { title: "Dinner" }))
  const source = gatewaySource({
    connect: async () => gateway.client,
    clock,
    onTimersRang: (rings) => told.push(rings),
  })
  source.subscribe(() => {})
  await flush()
  expect(told).toEqual([])

  gateway.rows.set(chat, { ...row(chat, { title: "Dinner" }), rings: [ring] })
  gateway.publishList()
  await flush()
  gateway.publishList()
  await flush()
  expect(told).toHaveLength(1)
  expect(told[0]).toMatchObject([
    { conversationId: chat, question: "Time’s up: Tea", conversationTitle: "Dinner" },
  ])

  gateway.rows.set(chat, row(chat, { title: "Dinner" }))
  gateway.publishList()
  await flush()
  expect(told.at(-1)).toEqual([])
  source.dispose()
})
