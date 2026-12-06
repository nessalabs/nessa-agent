import { useCallback, useMemo, useState } from "react"
import { useTeamRead, type Shown } from "../../teams"
import {
  forbidden,
  type CostLimit,
  type LimitChange,
  type Limits,
  type UsageReadFailure,
} from "../../usage"
import type { UsageGateway } from "../adapters/usage-gateway"

const none: readonly CostLimit[] = []

export interface LimitsRead {
  readonly read: Shown<Limits>
  readonly limits: readonly CostLimit[]
  readonly known: boolean
  readonly failure: UsageReadFailure | undefined
  readonly change: (change: LimitChange) => Promise<void>
}

export function useLimits(gateway: UsageGateway | undefined): LimitsRead {
  const [read, reread] = useTeamRead(
    useMemo(() => (gateway ? () => gateway.limits() : undefined), [gateway]),
    gateway ? "limits" : "",
  )
  const [learned, setLearned] = useState(0)
  const revision = Math.max(read.kind === "read" ? read.value.revision : 0, learned)
  const change = useCallback(
    async (next: LimitChange) => {
      if (!gateway) return
      try {
        const left = await gateway.change(revision, next)
        setLearned((was) => Math.max(was, left))
      } finally {
        reread()
      }
    },
    [gateway, revision, reread],
  )
  const known = read.kind === "read" && !read.stale
  return {
    read,
    limits: known ? read.value.limits : none,
    known,
    failure: recoverable([["limits", read]]),
    change,
  }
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
