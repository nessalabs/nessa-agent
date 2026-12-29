import { useEffect, useState, type RefObject } from "react"

export function useWatchedRow(
  scroller: RefObject<HTMLElement | null>,
  loaded: boolean,
): string | null {
  const [watched, setWatched] = useState<string | null>(null)
  useEffect(() => {
    const within = scroller.current
    if (!within) return
    const started = (event: Event) => {
      const row =
        event.target instanceof HTMLVideoElement
          ? event.target.closest<HTMLElement>("[data-virtual-row]")
          : null
      if (row?.dataset.key !== undefined) setWatched(row.dataset.key)
    }
    within.addEventListener("play", started, { capture: true })
    return () => within.removeEventListener("play", started, { capture: true })
  }, [scroller, loaded])
  return watched
}
