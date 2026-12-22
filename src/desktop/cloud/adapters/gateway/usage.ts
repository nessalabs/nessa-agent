import {
  CloudUsageErrorCode,
  NessaCloudUsageError,
  type NessaCloudApi,
  type NessaCloudUsage,
  type NessaCloudUsageAmount,
} from "@nessa/client"
import type { UsageSource } from "../../application/ports"
import { CloudRefused, type CloudRefusal } from "../../model/refusal"
import type { CloudUsage, Meter } from "../../model/usage"

export interface CloudUsageClient {
  readonly nessaCloud?: Pick<NessaCloudApi, "usage">
}

export type Follow = UsageSource["follow"]

export function gatewayUsage({
  connected,
  changes,
}: {
  connected: () => Promise<CloudUsageClient>
  changes: readonly Follow[]
}): UsageSource {
  return {
    usage: async (accountId) => {
      try {
        const { nessaCloud } = await connected()
        if (!nessaCloud) throw new Error("Nessa Cloud unavailable")
        const usage = await nessaCloud.usage()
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

export function windowReturns(
  host: Pick<Window, "addEventListener" | "removeEventListener">,
): Follow {
  return (changed) => {
    host.addEventListener("focus", changed)
    return () => host.removeEventListener("focus", changed)
  }
}

function usageOf(usage: NessaCloudUsage): CloudUsage {
  return {
    tier: usage.tier,
    publishing: usage.publishing === "paused" ? "paused" : "on",
    publishedPages: meter(usage.pages),
    liveSeconds: meter(usage.liveSeconds),
    copiedBytes: meter(usage.copiedBytes),
    readAt: usage.readAt,
  }
}

function meter({ used, limit }: NessaCloudUsageAmount): Meter {
  return { used, most: limit ?? null }
}

const refusals: Readonly<Record<CloudUsageErrorCode, CloudRefusal["kind"]>> = {
  [CloudUsageErrorCode.InvalidRequest]: "malformed",
  [CloudUsageErrorCode.VaultLocked]: "locked",
  [CloudUsageErrorCode.NessaCloudNotConfigured]: "not_available",
  [CloudUsageErrorCode.NessaCloudNotConnected]: "signed_out",
  [CloudUsageErrorCode.NessaCloudUpstreamUnavailable]: "unavailable",
}

function refusalFrom(cause: unknown): CloudRefusal {
  const code = cause instanceof NessaCloudUsageError ? cause.refusal : undefined
  return { kind: code === undefined ? "unanswered" : refusals[code] } as CloudRefusal
}
