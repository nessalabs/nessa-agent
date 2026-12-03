import { useCallback, useEffect, useReducer, useRef } from "react"
import { noRead, teamReadReducer, type TeamRead } from "../model/team-reads"

export function useTeamRead<T>(
  load: (() => Promise<T>) | undefined,
  key: string,
): readonly [TeamRead<T>, () => void] {
  const [state, dispatch] = useReducer(teamReadReducer<T>, undefined, () => noRead<T>())
  const asked = useRef(0)
  const latest = useRef({ load, key })
  latest.current = { load, key }
  const reread = useCallback(() => {
    const { load: read, key: readKey } = latest.current
    if (!read) return
    asked.current += 1
    const seq = asked.current
    dispatch({ type: "ask", key: readKey })
    read().then(
      (value) => dispatch({ type: "answer", seq, value }),
      (error: unknown) => dispatch({ type: "fail", seq, error }),
    )
  }, [])
  useEffect(() => {
    reread()
  }, [reread, key])
  const shown = state.key === key ? state : noRead<T>()
  return [shown, reread] as const
}
