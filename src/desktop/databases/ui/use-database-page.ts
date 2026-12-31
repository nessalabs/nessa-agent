import { useEffect, useReducer, useState } from "react"
import { useWhenTurnEnds } from "../../ui/use-chat-look"
import { unanswered, type DatabasesSource } from "../application/ports"
import { databasePage, newPage } from "../model/page"

export function useDatabasePage({
  source,
  sessionId,
  isWorking,
}: {
  source: DatabasesSource
  sessionId: string
  isWorking: boolean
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
  useWhenTurnEnds(isWorking, ended)
  return { page, did }
}
