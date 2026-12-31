import { useEffect, useReducer, useRef, useState } from "react"
import { useWhenTurnEnds } from "../../ui/use-chat-look"
import type { FoundRequests } from "../application/found-requests"
import { newPage, requestsPage } from "../model/page"

export function useRequestsPage({
  source,
  sessionId,
  project,
  isWorking,
  servicesAt,
}: {
  source: Pick<FoundRequests, "ask">
  sessionId: string
  project: string
  isWorking: boolean
  servicesAt: string | undefined
}) {
  const [page, did] = useReducer(requestsPage, newPage)
  const { asking } = page
  const asked = useRef(new Set<number>())
  useEffect(() => {
    for (const question of asking) {
      const { ask } = question
      if (asked.current.has(ask)) continue
      asked.current.add(ask)
      void source.ask(sessionId, project, question).then((told) => did({ ...told, ask }))
    }
  }, [source, sessionId, project, asking])
  const [look] = useState(() => () => did({ did: "look" }))
  useWhenTurnEnds(isWorking, look)
  const [seenAt, setSeenAt] = useState(servicesAt)
  if (seenAt !== servicesAt) {
    setSeenAt(servicesAt)
    look()
  }
  return { page, did }
}
