import { useCallback, useEffect, useReducer, useRef } from "react"
import type { ServicesSource } from "../application/ports"
import type { ServiceAct } from "../model/service"
import { looksAgain, newServiceList, serviceList } from "../model/service-list"

const LOOK_AGAIN_MS = 3_000

const unanswered = () => ({ ok: false, why: "unanswered" }) as const

export function useServices({
  source,
  sessionId,
  at,
}: {
  source: ServicesSource
  sessionId: string
  at: string | undefined
}) {
  const [list, dispatch] = useReducer(serviceList, newServiceList)
  const asks = useRef(0)
  const read = useCallback(async () => {
    const ask = ++asks.current
    dispatch({ kind: "asked", ask })
    const answer = await source.list(sessionId).catch(unanswered)
    dispatch(
      answer.ok
        ? { kind: "listed", ask, services: answer.value }
        : { kind: "unread", ask, why: answer.why },
    )
  }, [source, sessionId])
  useEffect(() => void read(), [read, at])
  const again = looksAgain(list) ? list.asked : undefined
  useEffect(() => {
    if (again === undefined) return
    const timer = setTimeout(() => void read(), LOOK_AGAIN_MS)
    return () => clearTimeout(timer)
  }, [again, read])
  const act = useCallback(
    async (serviceId: string, what: ServiceAct) => {
      dispatch({ kind: "acted", serviceId, act: what })
      const answer = await source.act(sessionId, serviceId, what).catch(unanswered)
      await read()
      dispatch({
        kind: "answered",
        serviceId,
        ...(answer.ok ? {} : { why: answer.why }),
      })
    },
    [source, sessionId, read],
  )
  return { list, read, act }
}
