import { useCallback, useEffect, useRef, useState } from "react"
import { useElapsed, useVisibilityPoll } from "../../../clock"
import type { Film } from "../application/ports"
import { filmFrameMs, mostFilmMs } from "../model/film"

export interface Filming {
  readonly ms: number | undefined
  readonly toggle: () => void
}

interface Rolling {
  readonly film: Film
  readonly since: number
}

export function useFilm({
  roll,
  begin,
  onFilm,
}: {
  roll: number
  begin: (turn: number, onFull: () => void) => Film | undefined
  onFilm: (video: Blob | undefined) => void
}): Filming {
  const elapsed = useElapsed()
  const rolling = useRef<Rolling>(undefined)
  const told = useRef(onFilm)
  told.current = onFilm
  const [ms, setMs] = useState<number>()
  const end = useCallback(() => {
    const film = rolling.current?.film
    rolling.current = undefined
    setMs(undefined)
    void film?.end().then((video) => told.current(video))
  }, [])
  useEffect(() => end, [end])
  const isRolling = ms !== undefined
  useEffect(() => {
    if (!isRolling) return
    const timer = window.setTimeout(end, mostFilmMs)
    return () => window.clearTimeout(timer)
  }, [isRolling, end])
  useVisibilityPoll({
    enabled: isRolling,
    intervalMs: filmFrameMs,
    onPoll: () => {
      if (!rolling.current) return
      const { film, since } = rolling.current
      film.draw(roll)
      setMs(1_000 * Math.floor((elapsed() - since) / 1_000))
    },
  })
  const toggle = () => {
    if (rolling.current) return end()
    const film = begin(roll, end)
    if (!film) return onFilm(undefined)
    rolling.current = { film, since: elapsed() }
    setMs(0)
  }
  return { ms, toggle }
}
