import {
  CloudUsageErrorCode,
  failedRun,
  refusalAmong,
  refusalCode,
  type ClientGroups,
  type NessaCloudUsage,
  type NessaCloudUsageAmount,
} from "@nessa/client/internal"
import type { UsageSource } from "../../application/ports"
import { CloudRefused, inRun, type CloudRefusal } from "../../model/refusal"
import type { CloudUsage, Meter } from "../../model/usage"
import type { Follow } from "./follow"

const usageRefusal = refusalAmong(CloudUsageErrorCode)

export function gatewayUsage({
  connected,
  changes,
}: {
  connected: () => Promise<Pick<ClientGroups, "cloud">>
  changes: readonly Follow[]
}): UsageSource {
  return {
    usage: async (accountId) => {
      try {
        const { cloud } = await connected()
        const usage = await cloud.getUsage()
        if (usage.account !== accountId) throw new CloudRefused({ kind: "signed_out" })
        return usageOf(usage)
      } catch (cause) {
        if (cause instanceof CloudRefused) throw cause
        throw new CloudRefused(refusalFrom(cause))
      }
    },
    follow: (changed) => {
      const stops = changes.map((follow) => follow(changed))
      return () => stops.forEach((stop) => stop())
    },
  }
}

function usageOf(usage: NessaCloudUsage): CloudUsage {
  return {
    tier: usage.tier,
    publishing: usage.publishing === "paused" ? "paused" : "on",
    publishedPages: meter(usage.pages),
    liveSeconds: meter(usage.liveSeconds),
    storedBytes: meter(usage.storedBytes),
    readAt: usage.readAtMs,
  }
}

function meter({ used, limit }: NessaCloudUsageAmount): Meter {
  return { used, most: limit ?? null }
}

const refusals: Readonly<Record<CloudUsageErrorCode, CloudRefusal["kind"]>> = {
  [CloudUsageErrorCode.VaultLocked]: "locked",
  [CloudUsageErrorCode.CloudNotSetUp]: "not_available",
  [CloudUsageErrorCode.CloudNotConnected]: "signed_out",
  [CloudUsageErrorCode.CloudUnreachable]: "unavailable",
}

const beforeTheUsage: ReadonlyMap<string | undefined, CloudRefusal["kind"]> = new Map([
  ["not_supported", "not_available"],
  ["invalid_request", "malformed"],
  ["busy", "unavailable"],
  ["unavailable", "unavailable"],
])

function refusalFrom(cause: unknown): CloudRefusal {
  const code = usageRefusal(cause)
  const kind =
    code === undefined
      ? (beforeTheUsage.get(refusalCode(cause)) ?? "unanswered")
      : refusals[code]
  return inRun({ kind } as CloudRefusal, failedRun(cause))
}
