import { useEffect, useState, type RefObject } from "react"
import { isInView } from "../model/open-views"

const STEPS = Array.from({ length: 1_001 }, (_, step) => step / 1_000)

export type Sight = ReadonlyMap<string, "in" | "out">

const cardsIn = (chat: HTMLElement) =>
  new Set(chat.querySelectorAll<HTMLElement>("[data-view]"))

const sameCards = (a: ReadonlySet<HTMLElement>, b: ReadonlySet<HTMLElement>) =>
  a.size === b.size && [...a].every((card) => b.has(card))

export function useViewsInSight(chat: RefObject<HTMLElement | null>): Sight {
  const [sight, setSight] = useState<Sight>(() => new Map())
  useEffect(() => {
    const place = chat.current
    if (!place || typeof IntersectionObserver === "undefined") return
    let cards: ReadonlySet<HTMLElement> = new Set()
    const observer = new IntersectionObserver(
      (entries) => {
        const room = place.clientHeight
        if (room === 0) return
        setSight((was) => {
          const next = new Map(was)
          for (const { target, intersectionRect, boundingClientRect } of entries) {
            const id = (target as HTMLElement).dataset["view"]
            if (id === undefined || !target.isConnected) continue
            const whole = Math.min(boundingClientRect.height, room)
            const part = whole > 0 ? intersectionRect.height / whole : 0
            next.set(id, isInView(next.get(id) === "in", part) ? "in" : "out")
          }
          const same = [...next].every(([id, seen]) => was.get(id) === seen)
          return same ? was : next
        })
      },
      { threshold: STEPS },
    )
    const watch = () => {
      const now = cardsIn(place)
      if (sameCards(cards, now)) return
      for (const card of cards) if (!now.has(card)) observer.unobserve(card)
      for (const card of now) if (!cards.has(card)) observer.observe(card)
      cards = now
      const ids = new Set([...now].map((card) => card.dataset["view"]))
      setSight((was) => new Map([...was].filter(([id]) => ids.has(id))))
    }
    watch()
    const changes = new MutationObserver(watch)
    changes.observe(place, { childList: true, subtree: true })
    return () => {
      observer.disconnect()
      changes.disconnect()
    }
  }, [chat])
  return sight
}
