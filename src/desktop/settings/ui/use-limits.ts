import { useCallback, useMemo, useRef, useState } from "react"
import type { Shown } from "../../teams"
import { useTeamRead } from "../../teams/ui/use-team-read"
import type { CostLimit, LimitChange, Limits, UsageReadFailure } from "../../usage"
import { usageAccess, type UsageAccess } from "../../usage/model/usage-access"
import { forbidden } from "../../usage/ui/refusal-text"
import type { UsageGateway } from "../adapters/usage-gateway"

const none: readonly CostLimit[] = []

export interface LimitsRead {
  readonly read: Shown<Limits>
  readonly limits: readonly CostLimit[]
  readonly known: boolean
  readonly failure: UsageReadFailure | undefined
  readonly access: UsageAccess
  readonly reread: () => void
  readonly change: (change: LimitChange) => Promise<void>
}

export const noLimits: LimitsRead = {
  read: { kind: "reading" },
  limits: none,
  known: false,
  failure: undefined,
  access: "open",
  reread: () => {},
  change: async () => {},
}

function accessOf(gateway: UsageGateway | undefined, read: Shown<Limits>): UsageAccess {
  if (!gateway) return usageAccess({ kind: "none" })
  if (read.kind === "reading") return usageAccess({ kind: "reading" })
  const failed = read.kind === "failed" ? read : read.stale
  return usageAccess(
    failed
      ? { kind: "failed", forbidden: forbidden(failed.error) }
      : { kind: "answered" },
  )
}

export function useLimits(
  gateway: UsageGateway | undefined,
  wanted: boolean,
  workspaceId = "",
): LimitsRead {
  const currentWorkspaceRef = useRef(workspaceId)
  currentWorkspaceRef.current = workspaceId
  const asked = gateway !== undefined && wanted
  const [read, reread] = useTeamRead(
    useMemo(
      () => (gateway && asked ? () => gateway.limits() : undefined),
      [gateway, asked],
    ),
    asked ? `limits:${workspaceId}` : "",
  )
  const [learned, setLearned] = useState<{ workspaceId: string; revision: number }>({
    workspaceId,
    revision: 0,
  })
  const learnedRevision = learned.workspaceId === workspaceId ? learned.revision : 0
  const revision = Math.max(
    read.kind === "read" ? read.value.revision : 0,
    learnedRevision,
  )
  const change = useCallback(
    async (next: LimitChange) => {
      if (!gateway) return
      try {
        const left = await gateway.change(revision, next)
        if (currentWorkspaceRef.current !== workspaceId) return
        setLearned((was) => ({
          workspaceId,
          revision: Math.max(was.workspaceId === workspaceId ? was.revision : 0, left),
        }))
      } finally {
        if (currentWorkspaceRef.current === workspaceId) {
          reread()
        }
      }
    },
    [gateway, revision, reread, workspaceId],
  )
  const known = read.kind === "read" && !read.stale
  const limits = known ? read.value.limits : none
  const failure = useMemo(() => recoverable([["limits", read]]), [read])
  const access = accessOf(gateway, read)
  return useMemo(
    () => ({ read, limits, known, failure, access, reread, change }),
    [read, limits, known, failure, access, reread, change],
  )
}

export function recoverable(
  reads: readonly (readonly [UsageReadFailure["what"], Shown<unknown>])[],
): UsageReadFailure | undefined {
  const failed = reads.flatMap(([what, read]) => {
    const failure =
      read.kind === "failed" ? read : read.kind === "read" ? read.stale : undefined
    return failure && !forbidden(failure.error) ? [{ what, failure }] : []
  })
  const [first] = failed
  return first
    ? {
        what: first.what,
        error: first.failure.error,
        retry: () => failed.forEach(({ failure }) => failure.retry()),
      }
    : undefined
}
