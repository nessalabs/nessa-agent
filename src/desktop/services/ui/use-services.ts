import { useEffect, useSyncExternalStore } from "react"
import type { ServicesSource } from "../application/ports"
import { serviceListOf } from "../application/service-lists"

export function useServices({
  source,
  sessionId,
  at,
}: {
  source: ServicesSource
  sessionId: string
  at: string | undefined
}) {
  const { now, watch, follow, read, act } = serviceListOf(source, sessionId)
  const list = useSyncExternalStore(watch, now)
  useEffect(() => follow(at), [follow, at])
  return { list, read, act }
}
