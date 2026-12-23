import { expect, it } from "vitest"
import { CallFailed, Refusal } from "../application/call-errors.js"
import { answeringClient, losing, refusing } from "./testing.js"

const share = {
  resource: { kind: "conversation", id: "c1" },
  subject: { kind: "person", id: "kai" },
  access: "read",
} as const

it("[GROUPS-008|test|as-the-real-one] sends, reads and refuses as the real client does", async () => {
  const { calls, asked } = answeringClient({
    "share.list": () => ({ shares: [], serverNowMs: 1 }),
    "share.grant": () => {
      throw refusing("share_changed")
    },
  })
  await expect(calls.sharing.listShares({ resource: share.resource })).resolves.toEqual({
    shares: [],
    serverNowMs: 1,
  })
  const refused = await calls.sharing.setShare(share).catch((error: unknown) => error)
  expect(refused).toBeInstanceOf(Refusal)
  expect(refused).toMatchObject({ method: "share.grant", code: "share_changed" })
  expect(asked).toEqual([
    { method: "share.list", params: { resource: share.resource } },
    { method: "share.grant", params: { ...share, requestId: "request-1" } },
  ])
})

it("[GROUPS-008|test|answers-the-contract] does not take an answer the gateway could not give", async () => {
  const { calls } = answeringClient({
    "share.list": () => ({ shares: [], serverNowMs: "now" }) as never,
    "share.revoke": () => {
      throw losing()
    },
  })
  await expect(
    calls.sharing.listShares({ resource: share.resource }),
  ).rejects.toMatchObject({ name: "CallFailed", reason: "unreadable" })
  const { access: _none, ...revoked } = share
  const lost = await calls.sharing.revokeShare(revoked).catch((error: unknown) => error)
  expect(lost).toBeInstanceOf(CallFailed)
  expect(lost).toMatchObject({ applied: "unknown" })
  await expect(calls.sharing.listShareOffers()).rejects.toThrow(
    "The test answers no share.offers",
  )
})
