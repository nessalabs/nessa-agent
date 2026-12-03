import { useCallback, useEffect, useReducer, useRef } from "react"
import { noRead, teamReadReducer, type TeamRead } from "../model/team-reads"

export function useTeamRead<T>(
  load: (() => Promise<T>) | undefined,
  key: string,
): readonly [TeamRead<T>, () => void] {
  const [state, dispatch] = useReducer(teamReadReducer<T>, undefined, () => noRead<T>())
  const asked = useRef(0)
  const latest = useRef(load)
  latest.current = load
  const reread = useCallback(() => {
    const read = latest.current
    if (!read) return
    asked.current += 1
    const seq = asked.current
    dispatch({ type: "ask" })
    read().then(
      (value) => dispatch({ type: "answer", seq, value }),
      (error: unknown) => dispatch({ type: "fail", seq, error }),
    )
  }, [])
  useEffect(() => {
    reread()
  }, [reread, key])
  return [state, reread] as const
}
