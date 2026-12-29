import { useCallback, useLayoutEffect, useRef, useState, type RefObject } from "react"
import type { BrowserPage, PreviewBounds } from "../../host/window"
import { useElapsed } from "../../clock"
import { useBrowserRuntime } from "./browser-runtime"
import { browserPlace, browserViewport, type BrowserPlace } from "./browser-viewport"
import {
  coverWork,
  holdsOverlay,
  liveCover,
  pageCover,
  stepCover,
  type PageCover,
  type PageCoverEvent,
} from "./page-cover"

export type CoverRect = { left: number; top: number; width: number; height: number }

export interface CoveredView {
  key(): string | null
  shown(): boolean
  settled(): boolean
  url(): string
  generation(): number
  snapshot(key: string): Promise<BrowserPage | null>
  place(key: string, bounds: PreviewBounds | null): Promise<unknown>
}

export interface PageCoverControls {
  readonly cover: PageCover
  readonly rect: CoverRect | null
  step(event: PageCoverEvent): void
  prepare(): void
  leave(): Promise<boolean>
  follow(place: BrowserPlace | null): Promise<PreviewBounds | null>
  replace(): void
  reset(): void
  uncovered(): boolean
}

const fills = (drawn: CoverRect, slot: DOMRect) =>
  [drawn.left, drawn.top, drawn.width - slot.width, drawn.height - slot.height].every(
    (gap) => Math.abs(gap) < 0.5,
  )

export function usePageCover(
  slot: RefObject<HTMLElement | null>,
  covered: CoveredView,
): PageCoverControls {
  const { overlays } = useBrowserRuntime()
  const now = useElapsed()
  const view = useRef(covered)
  useLayoutEffect(() => {
    view.current = covered
  }, [covered])
  const coverRef = useRef<PageCover>(liveCover)
  const overlaysOver = useRef<readonly Element[]>([])
  const [cover, setCover] = useState<PageCover>(liveCover)
  const [rect, setRect] = useState<CoverRect | null>(null)
  const issued = useRef(new Set<string>())
  const placed = useRef("")
  const leaving = useRef<((covered: boolean) => void) | null>(null)

  const step = useCallback(
    (event: PageCoverEvent) => {
      const previous = coverRef.current
      const next = stepCover(previous, event)
      if (next === previous) return
      coverRef.current = next
      setCover(next)
      if (next.kind === "covered" || next.kind === "bare")
        leaving.current?.(next.kind === "covered")
      const key = view.current.key()
      if (key) overlays.hold(key, holdsOverlay(next) ? overlaysOver.current : [])
      if (next.kind === "painting" && previous.kind !== "painting" && slot.current) {
        const at = slot.current.getBoundingClientRect()
        const zoom = Number(document.documentElement.dataset.zoom ?? 1)
        const bounds = placed.current
          ? (JSON.parse(placed.current) as CoverRect | null)
          : null
        const drawn = bounds && {
          left: bounds.left / zoom - at.left,
          top: bounds.top / zoom - at.top,
          width: bounds.width / zoom,
          height: bounds.height / zoom,
        }
        setRect(drawn && fills(drawn, at) ? null : drawn)
        const ask = next.ask
        setTimeout(() => step({ kind: "failed", ask }), pageCover.askMs)
      }
      const work = coverWork(next)
      if (!key || work.kind === "none") return
      const name =
        work.kind === "snapshot"
          ? `${work.kind}:${work.ask}`
          : `${work.kind}:${work.ask}:${work.tries}`
      if (issued.current.has(name)) return
      issued.current.add(name)
      const still = () => view.current.key() === key
      if (work.kind === "snapshot") {
        const generation = view.current.generation()
        let settled = false
        const timer = setTimeout(() => {
          if (settled) return
          settled = true
          step({ kind: "failed", ask: work.ask })
        }, pageCover.askMs)
        void view.current
          .snapshot(key)
          .catch(() => null)
          .then((page) => {
            clearTimeout(timer)
            if (settled || !still()) return
            settled = true
            if (page?.snapshot && page.url === view.current.url())
              step({
                kind: "pictured",
                ask: work.ask,
                generation,
                image: page.snapshot,
                now: now(),
              })
            else step({ kind: "failed", ask: work.ask })
          })
        return
      }
      const refused = () => {
        placed.current = ""
        setTimeout(() => {
          if (still())
            step({ kind: "refused", work: work.kind, ask: work.ask, tries: work.tries })
        }, pageCover.retryMs)
      }
      if (work.kind === "hide") {
        placed.current = JSON.stringify(null)
        void view.current.place(key, null).then(() => {
          if (still()) step({ kind: "hidden", ask: work.ask })
        }, refused)
        return
      }
      const bounds =
        view.current.shown() && slot.current ? browserViewport(slot.current) : null
      placed.current = JSON.stringify(bounds)
      void view.current.place(key, bounds).then(() => {
        if (still())
          step({
            kind: "shown",
            ask: work.ask,
            generation: view.current.generation(),
          })
      }, refused)
    },
    [now, overlays, slot],
  )

  const over = useCallback(
    (place: BrowserPlace | null) => {
      overlaysOver.current = place?.kind === "overlay" ? place.over : []
      step({
        kind: "over",
        over: place?.kind === "overlay" || leaving.current !== null,
        generation: view.current.generation(),
        now: now(),
      })
      const key = view.current.key()
      if (key)
        overlays.hold(key, holdsOverlay(coverRef.current) ? overlaysOver.current : [])
    },
    [overlays, step, now],
  )

  useLayoutEffect(
    () =>
      overlays.listen(() => {
        if (slot.current && view.current.settled() && view.current.shown())
          over(browserPlace(slot.current))
      }),
    [overlays, over, slot],
  )

  const prepare = useCallback(() => {
    if (!view.current.settled() || !view.current.shown()) return
    step({ kind: "prepare", generation: view.current.generation() })
  }, [step])

  const leave = useCallback(() => {
    if (coverRef.current.kind === "covered") return Promise.resolve(true)
    if (!view.current.settled() || !view.current.shown()) return Promise.resolve(false)
    return new Promise<boolean>((resolve) => {
      leaving.current = resolve
      over(null)
    })
  }, [over])

  const follow = useCallback(
    async (place: BrowserPlace | null) => {
      const bounds = place?.kind === "shown" ? place.bounds : null
      over(place)
      const key = view.current.key()
      const following =
        coverRef.current.kind === "live" || coverRef.current.kind === "asking"
      if (key && following && place?.kind !== "overlay" && !leaving.current) {
        const geometry = JSON.stringify(bounds)
        if (geometry !== placed.current) {
          placed.current = geometry
          await view.current.place(key, bounds)
        }
      }
      return bounds
    },
    [over],
  )

  const replace = useCallback(() => {
    placed.current = ""
  }, [])

  const reset = useCallback(() => {
    issued.current.clear()
    const key = view.current.key()
    if (key) overlays.hold(key, [])
    overlaysOver.current = []
    coverRef.current = stepCover(coverRef.current, { kind: "reset" })
    setCover(coverRef.current)
  }, [overlays])

  const uncovered = useCallback(() => coverRef.current.kind === "live", [])

  return { cover, rect, step, prepare, leave, follow, replace, reset, uncovered }
}
