import { describe, expect, it, vi } from "vitest"
import {
  CloudUsageErrorCode,
  NessaCloudUsageError,
  NessaRpcError,
  type NessaCloudUsage,
} from "@nessa/client/internal"
import { refusalOf } from "../../model/refusal"
import { windowReturns } from "./follow"
import { gatewayUsage } from "./usage"

const answered: NessaCloudUsage = {
  needsUsername: false,
  account: "user_sam",
  tier: "pro",
  publishing: "allowed",
  pages: { used: 7, limit: 10 },
  liveSeconds: { used: 60, limit: 3600 },
  storedBytes: { used: 5 },
  publishesToday: { used: 1, limit: 50 },
  liveBytes: 10,
  pageBytes: 20,
  readAt: 30,
}

const source = (usage: () => Promise<NessaCloudUsage>) =>
  gatewayUsage({ connected: async () => ({ nessaCloud: { usage } }), changes: [] })

const refusedWith = async (cause: unknown) =>
  refusalOf(
    await source(async () => {
      throw cause
    })
      .usage("user_sam")
      .catch((error: unknown) => error),
  )

describe("usage read through the gateway", () => {
  it("[DEVRUN-008|test|usage] an outage keeps its run", async () => {
    const outage = new NessaRpcError("nessa_cloud_upstream_unavailable", "No.", {}, "R1")
    expect(await refusedWith(new NessaCloudUsageError(outage))).toEqual({
      kind: "unavailable",
      runId: "R1",
    })
  })

  it("[CLOUDPLAN-007|test|gateway-answer] keeps the cloud's numbers, plan and pause", async () => {
    expect(await source(async () => answered).usage("user_sam")).toEqual({
      tier: "pro",
      publishing: "on",
      publishedPages: { used: 7, most: 10 },
      liveSeconds: { used: 60, most: 3600 },
      storedBytes: { used: 5, most: null },
      readAt: 30,
    })
    const paused = source(async () => ({ ...answered, publishing: "paused" }))
    expect((await paused.usage("user_sam")).publishing).toBe("paused")
  })

  it("[CLOUDPLAN-003|test|another-account] refuses numbers of an account other than the one asked for", async () => {
    const asked = source(async () => answered).usage("user_maya")
    expect(refusalOf(await asked.catch((error: unknown) => error))).toEqual({
      kind: "signed_out",
    })
  })

  it.each([
    ["vault_locked", "locked"],
    ["nessa_cloud_not_connected", "signed_out"],
    ["nessa_cloud_not_configured", "not_available"],
    ["nessa_cloud_upstream_unavailable", "unavailable"],
    ["invalid_request", "malformed"],
    ["a_code_from_later", "unanswered"],
  ])("[CLOUDPLAN-007|test|gateway-refusals] %s is %s", async (code, kind) => {
    const cause = new NessaCloudUsageError(new NessaRpcError(code, "No."))
    expect(await refusedWith(cause)).toEqual({ kind })
  })

  it("[CLOUDPLAN-007|test|gateway-refusals] every code the gateway has is told apart from a lost answer", async () => {
    for (const code of Object.values(CloudUsageErrorCode)) {
      const cause = new NessaCloudUsageError(new NessaRpcError(code, "No."))
      expect((await refusedWith(cause)).kind).not.toBe("unanswered")
    }
    expect(await refusedWith(new Error("closed"))).toEqual({ kind: "unanswered" })
  })

  it("[CLOUDPLAN-007|test|gateway-refusals] each refusal is its own, so asking again is seen as new", async () => {
    const usage = source(async () => {
      throw new Error("closed")
    })
    const [first, second] = await Promise.allSettled([
      usage.usage("user_sam"),
      usage.usage("user_sam"),
    ])
    expect(first?.status === "rejected" && first.reason).not.toBe(
      second?.status === "rejected" && second.reason,
    )
  })

  it("[CLOUDPLAN-007|test|read-again-on-return] tells when the window is returned to, until it stops", () => {
    const host = new EventTarget() as Window
    const changed = vi.fn()
    const stop = gatewayUsage({
      connected: () => Promise.reject(new Error("unused")),
      changes: [windowReturns(host)],
    }).follow(changed)
    host.dispatchEvent(new Event("focus"))
    expect(changed).toHaveBeenCalledTimes(1)
    stop()
    host.dispatchEvent(new Event("focus"))
    expect(changed).toHaveBeenCalledTimes(1)
  })
})
