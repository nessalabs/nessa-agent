import { useContext, useMemo } from "react"
import { useTeamRead } from "../../teams/ui/use-team-read"
import { usageAccess, type UsageAccess } from "../../usage/model/usage-access"
import { forbidden } from "../../usage/ui/refusal-text"
import { UsageContext } from "./teams-context"

export function useUsageAccess(wanted: boolean): UsageAccess {
  const usage = useContext(UsageContext)
  const asked = usage !== undefined && wanted
  const [read] = useTeamRead(
    useMemo(() => (usage && asked ? () => usage.limits() : undefined), [usage, asked]),
    asked ? "access" : "",
  )
  if (!usage) return usageAccess({ kind: "none" })
  if (read.kind === "reading") return usageAccess({ kind: "reading" })
  return usageAccess(
    read.kind === "failed"
      ? { kind: "failed", forbidden: forbidden(read.error) }
      : { kind: "answered" },
  )
}
