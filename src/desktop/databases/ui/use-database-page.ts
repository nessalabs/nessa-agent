import { useEffect, useReducer, useState } from "react"
import { useWhenTurnEnds, type Turn } from "../../ui/use-chat-look"
import { unanswered, type DatabasesSource } from "../application/ports"
import { databasePage, newPage } from "../model/page"

export function useDatabasePage({
  source,
  sessionId,
  turn,
}: {
  source: DatabasesSource
  sessionId: string
  turn: Turn
}) {
  const [page, did] = useReducer(databasePage, newPage)
  const [view] = useState(() => crypto.randomUUID())
  const { waiting } = page
  useEffect(() => {
    if (waiting === undefined) return
    let isLeft = false
    void source
      .ask(sessionId, view, waiting)
      .catch(() => unanswered)
      .then((told) => (isLeft ? undefined : did({ ...told, ask: waiting.ask })))
    return () => void (isLeft = true)
  }, [source, sessionId, view, waiting])
  const [ended] = useState(() => () => did({ did: "turn_ended" }))
  useWhenTurnEnds(turn, ended)
  return { page, did }
}
