import { expect, it } from "vitest"

import { createServerApi } from "./server-api.js"

const health = { ok: true, runtimeStatus: "ready", uptimeMs: 1 }
const webhook = {
  pendingOutcome: "response",
  nativeMutations: "temporarily-unavailable",
  lastRefusal: "destination-refused",
}
const answering = (answer: unknown) =>
  createServerApi({ request: async () => answer }).health()

it("reads the health a gateway tells, with or without a webhook", async () => {
  await expect(answering(health)).resolves.toEqual(health)
  await expect(answering({ ...health, webhook })).resolves.toEqual({ ...health, webhook })
})

it("refuses health outside its schema", async () => {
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
    await expect(answering(bad)).rejects.toThrow("server.health")
})
