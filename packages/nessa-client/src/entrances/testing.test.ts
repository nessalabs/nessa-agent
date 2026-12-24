import { expect, it, vi } from "vitest"
import { CallFailed, Refusal } from "../application/call-errors.js"
import { answeringClient, losing, offline, refusing } from "./testing.js"

const share = {
  resource: { kind: "conversation", id: "c1" },
  subject: { kind: "person", id: "kai" },
  access: "read",
} as const

it("[GROUPS-008|test|as-the-real-one] sends, reads and refuses as the real client does", async () => {
  const { calls, asked } = answeringClient({
    "shares.list": () => ({ items: [], serverNowMs: 1 }),
    "shares.set": () => {
      throw refusing("revision_moved")
    },
  })
  await expect(calls.sharing.listShares({ resource: share.resource })).resolves.toEqual({
    shares: [],
    serverNowMs: 1,
  })
  const refused = await calls.sharing.setShare(share).catch((error: unknown) => error)
  expect(refused).toBeInstanceOf(Refusal)
  expect(refused).toMatchObject({ method: "shares.set", code: "revision_moved" })
  expect(asked).toEqual([
    { method: "shares.list", params: { resource: share.resource } },
    { method: "shares.set", params: { ...share, requestId: "request-1" } },
  ])
})

it("[GROUPS-008|test|answers-the-contract] does not take an answer the gateway could not give", async () => {
  const report = vi.fn()
  const { calls } = answeringClient(
    {
      "shares.list": () => ({ shares: [], serverNowMs: "now" }) as never,
      "shares.revoke": () => {
        throw losing()
      },
    },
    report,
  )
  await expect(
    calls.sharing.listShares({ resource: share.resource }),
  ).rejects.toMatchObject({ name: "CallFailed", reason: "unreadable" })
  const { access: _none, ...revoked } = share
  const lost = await calls.sharing.revokeShare(revoked).catch((error: unknown) => error)
  expect(lost).toBeInstanceOf(CallFailed)
  expect(lost).toMatchObject({ applied: "unknown" })
  await expect(calls.sharing.listShareOffers()).rejects.toThrow(
    "The test answers no shareOffers.list",
  )
  expect(report).toHaveBeenCalledExactlyOnceWith(
    new Error("The test answers no shareOffers.list"),
  )
})

it("[GROUPS-008|test|answers-the-contract] ends a call whose answer failed, and asks a lost read again", async () => {
  let reads = 0
  const mistake = new Error("a mistake in the test")
  const report = vi.fn()
  const { calls, asked } = answeringClient(
    {
      "shareOffers.list": () => {
        throw mistake
      },
      "shares.list": () => {
        reads += 1
        if (reads === 1) throw losing()
        return { items: [], serverNowMs: 1 }
      },
    },
    report,
  )
  await expect(calls.sharing.listShareOffers()).rejects.toMatchObject({
    code: "test_answer_failed",
  })
  expect(report).toHaveBeenCalledExactlyOnceWith(mistake)
  await calls.sharing.listShares({ resource: share.resource })
  expect(asked.map(({ method }) => method)).toEqual([
    "shareOffers.list",
    "shares.list",
    "shares.list",
  ])
})

it("[GROUPS-008|test|as-the-real-one] a call made while the connection is down was certainly not done", async () => {
  const { calls } = answeringClient({
    "shares.set": () => {
      throw offline()
    },
  })
  await expect(calls.sharing.setShare(share)).rejects.toMatchObject({
    name: "CallFailed",
    reason: "not_connected",
    applied: "no",
  })
})
