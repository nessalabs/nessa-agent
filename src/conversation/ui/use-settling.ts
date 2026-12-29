import { useEffect, useEffectEvent } from "react"
import { SETTLE_MS } from "../model/panel-asks"

export function useSettling(
  drawn: string | undefined,
  onSettled: (key: string) => void,
  onHidden: () => void,
) {
  const settled = useEffectEvent(onSettled)
  const hidden = useEffectEvent(onHidden)
  useEffect(() => {
    if (drawn === undefined) return
    let timer: number | undefined
    const watch = () => {
      window.clearTimeout(timer)
      if (document.visibilityState === "hidden") hidden()
      else timer = window.setTimeout(() => settled(drawn), SETTLE_MS)
    }
    watch()
    document.addEventListener("visibilitychange", watch)
    return () => {
      window.clearTimeout(timer)
      document.removeEventListener("visibilitychange", watch)
      hidden()
    }
  }, [drawn])
}
