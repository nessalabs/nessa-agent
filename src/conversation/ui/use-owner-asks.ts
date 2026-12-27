import { useEffect, useMemo, useRef, useState } from "react"
import { followOwnerAsks, waitsOnPerson, type WaitingAsk } from "../adapters/store/asks"
import { useConversationDispatch, useConversationSelector } from "../adapters/store/hooks"
import { openAsked } from "../adapters/store/slice"
import { canUseGateway } from "../../session"

export function useOwnerAsks(): ReadonlyMap<string, WaitingAsk> {
  const dispatch = useConversationDispatch()
  const gatewayAvailable = useConversationSelector((state) =>
    canUseGateway(state.session),
  )
  const [asks, setAsks] = useState<WaitingAsk[]>([])
  useEffect(() => {
    if (!gatewayAvailable) return
    return dispatch(followOwnerAsks(setAsks))
  }, [dispatch, gatewayAvailable])
  const opened = useRef(new Set<string>())
  useEffect(() => {
    for (const waiting of asks) {
      if (!waitsOnPerson(waiting)) continue
      if (opened.current.has(waiting.ask.askId)) continue
      opened.current.add(waiting.ask.askId)
      dispatch(
        openAsked({
          serverConversationId: waiting.serverConversationId,
          title: waiting.title,
        }),
      )
    }
  }, [dispatch, asks])
  return useMemo(
    () => new Map(asks.map((waiting) => [waiting.serverConversationId, waiting])),
    [asks],
  )
}
