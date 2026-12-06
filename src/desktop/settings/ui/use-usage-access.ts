import { useMemo } from "react"
import { useTeamRead } from "../../teams/ui/use-team-read"
import { usageAccess, type UsageAccess } from "../../usage/model/usage-access"
import { forbidden } from "../../usage/ui/refusal-text"
import type { UsageGateway } from "../adapters/usage-gateway"

export interface UsageAccessRead {
  readonly access: UsageAccess
  readonly ask: () => void
}

export function useUsageAccess(
  usage: UsageGateway | undefined,
  wanted: boolean,
): UsageAccessRead {
  const asked = usage !== undefined && wanted
  const [read, ask] = useTeamRead(
    useMemo(() => (usage && asked ? () => usage.limits() : undefined), [usage, asked]),
    asked ? "access" : "",
  )
  const failed =
    read.kind === "failed" ? read : read.kind === "read" ? read.stale : undefined
  const access = !usage
    ? usageAccess({ kind: "none" })
    : read.kind === "reading"
      ? usageAccess({ kind: "reading" })
      : usageAccess(
          failed
            ? { kind: "failed", forbidden: forbidden(failed.error) }
            : { kind: "answered" },
        )
  return useMemo(() => ({ access, ask }), [access, ask])
}
