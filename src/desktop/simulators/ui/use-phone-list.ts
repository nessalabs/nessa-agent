import { useCallback, useMemo, useRef } from "react"
import type { SimulatorsSource } from "../application/ports"

export function usePhoneList(source: SimulatorsSource) {
  const lists = useRef({ asked: 0, oldest: 0 })
  const ask = useCallback(async () => {
    const own = ++lists.current.asked
    const answer = await source.list()
    if (own < lists.current.oldest) return undefined
    lists.current.oldest = own
    return answer
  }, [source])
  const forget = useCallback(() => {
    lists.current.oldest = lists.current.asked + 1
  }, [])
  return useMemo(() => ({ ask, forget }), [ask, forget])
}
