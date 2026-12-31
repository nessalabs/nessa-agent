import { useEffect, useState, type RefObject } from "react"

export function useOnScreen(place: RefObject<Element | null>): boolean {
  const [isOnScreen, setIsOnScreen] = useState(false)
  useEffect(() => {
    const element = place.current
    if (!element) return
    let isNear = false
    const look = () => setIsOnScreen(isNear && document.visibilityState === "visible")
    const sight = new IntersectionObserver((entries) => {
      isNear = entries.at(-1)?.isIntersecting ?? false
      look()
    })
    sight.observe(element)
    document.addEventListener("visibilitychange", look)
    return () => {
      sight.disconnect()
      document.removeEventListener("visibilitychange", look)
    }
  }, [place])
  return isOnScreen
}
