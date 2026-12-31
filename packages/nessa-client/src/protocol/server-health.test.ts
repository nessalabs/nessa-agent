import "./product-shapes-at-once.js"
import { expect, it } from "vitest"

import { checkedAnswer } from "./answer-rules.js"

const health = { ok: true, runtimeStatus: "ready", uptimeMs: 1 }
const webhook = {
  pendingOutcome: "response",
  nativeMutations: "temporarily-unavailable",
  lastRefusal: "destination-refused",
}
const answering = (answer: unknown) => checkedAnswer("gateway.getHealth", answer, {})

it("reads the health a gateway tells, with or without a webhook", () => {
  expect(answering(health)).toEqual(health)
  expect(answering({ ...health, webhook })).toEqual({ ...health, webhook })
})

it("refuses health outside its schema", () => {
  for (const bad of [
    null,
    { ...health, runtimeStatus: "garbage" },
    { ...health, uptimeMs: -1 },
    ...[
      null,
      true,
      {},
      { ...webhook, pendingOutcome: "delivered" },
      { ...webhook, nativeMutations: "ready" },
      { ...webhook, lastRefusal: null },
      { ...webhook, lastRefusal: "revoked" },
    ].map((bad) => ({ ...health, webhook: bad })),
  ])
    expect(() => answering(bad)).toThrow("gateway.getHealth")
})
