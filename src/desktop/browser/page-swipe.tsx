import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react"
import type { ReactNode } from "react"
import { useElapsed } from "../../clock"
import { hostPath } from "./browser-address"
import { holdSwipes, listenSwipes, loadTrail, tapTrackpad } from "./browser-everyday"
import {
  noSwipe,
  pullOf,
  stepSwipe,
  type PageSwipe,
  type PageSwipeEvent,
  type SwipeGo,
  type Ways,
} from "./model/page-swipe"
import { useBrowserOverlay } from "./overlay-hold"
import { SiteIcon } from "./site-icon"
import { restMs, useSwipeRest } from "./swipe-rest"
import { usePageSwipeMotion, type SwipeParts } from "./page-swipe-motion"
import "./page-swipe.css"

type List = Extract<PageSwipe, { kind: "list" }>
type Drawn = Extract<PageSwipe, { kind: "pull" }>["direction"]

export interface PageSwipeHost {
  key(): string | null
  can(): Ways
  go(to: SwipeGo): void
  takeKeyboard(key: string): void
}

const directions = ["back", "forward"] as const

export function usePageSwipe(host: PageSwipeHost): {
  readonly layer: ReactNode
  readonly close: () => void
} {
  const now = useElapsed()
  const [rest] = useSwipeRest()
  const [swipe, setSwipe] = useState<PageSwipe>(noSwipe)
  const [drawn, setDrawn] = useState(false)
  const at = useRef<PageSwipe>(noSwipe)
  const depth = useRef<{ depth: number; direction: Drawn }>({
    depth: 0,
    direction: "back",
  })
  const owner = useRef<string | null>(null)
  const current = useRef(host)
  useLayoutEffect(() => {
    current.current = host
  }, [host])
  const send = useCallback((event: PageSwipeEvent) => {
    const was = at.current
    const { next, tap, go } = stepSwipe(was, event)
    const key = owner.current
    if (next === was || !key) return
    at.current = next
    setSwipe(next)
    if (next.kind !== "rest") setDrawn(true)
    if ((next.kind === "list") !== (was.kind === "list")) {
      void holdSwipes(key, next.kind === "list")
      if (next.kind === "list") current.current.takeKeyboard(key)
    }
    if (tap) void tapTrackpad(key, tap)
    if (go && current.current.key() === key) current.current.go(go)
  }, [])
  const close = useCallback(() => send({ kind: "closed" }), [send])
  useEffect(() => {
    let live = true
    let stop = () => {}
    void listenSwipes(({ key, fingers, dx, dy }) => {
      if (!live || key !== current.current.key()) return
      if (fingers === "lifted" || fingers === "cancelled")
        return send({ kind: fingers, now: now() })
      if (fingers === "moved") return send({ kind: "moved", dx, dy, now: now() })
      const fresh = at.current.kind !== "list"
      owner.current = key
      send({
        kind: "began",
        dx,
        dy,
        from: fresh ? pullOf(depth.current.depth, depth.current.direction) : 0,
        can: current.current.can(),
        now: now(),
      })
      if (!fresh) return
      for (const direction of directions)
        void loadTrail(key, direction).then((pages) => {
          if (live && pages && owner.current === key)
            send({ kind: "trail", direction, pages })
        })
    }).then((unlisten) => {
      if (live) stop = unlisten
      else unlisten()
    })
    return () => {
      live = false
      stop()
      if (owner.current) void holdSwipes(owner.current, false)
    }
  }, [now, send])
  return {
    close,
    layer: drawn ? (
      <PageSwipeLayer
        swipe={swipe}
        rest={restMs(rest)}
        now={now}
        send={send}
        onDepth={(drawnDepth, direction) => {
          depth.current = { depth: drawnDepth, direction }
        }}
        onGone={() => setDrawn(false)}
      />
    ) : null,
  }
}

function PageSwipeLayer({
  swipe,
  rest,
  now,
  send,
  onDepth,
  onGone,
}: {
  swipe: PageSwipe
  rest: number | null
  now: () => number
  send: (event: PageSwipeEvent) => void
  onDepth: (depth: number, direction: Drawn) => void
  onGone: () => void
}) {
  const parts = useRef<SwipeParts>({
    layer: null,
    drop: null,
    skin: null,
    arrow: null,
    list: null,
    rows: null,
    light: null,
    fill: null,
  })
  const [list, setList] = useState<List | null>(null)
  if (swipe.kind === "list" && swipe !== list) setList(swipe)
  if (swipe.kind === "pull" && list) setList(null)
  const open = swipe.kind === "list"
  useBrowserOverlay(true)
  usePageSwipeMotion({ swipe, rest, now, send, parts, onDepth, onGone })
  useEffect(() => {
    if (!open) return
    const before = document.activeElement
    parts.current.list?.focus({ preventScroll: true })
    const onKey = (event: KeyboardEvent) => {
      const by = event.key === "ArrowUp" ? 1 : event.key === "ArrowDown" ? -1 : null
      if (by) send({ kind: "step", by, now: now() })
      else if (event.key === "Enter") send({ kind: "chosen", at: null })
      else if (event.key === "Escape") send({ kind: "closed" })
      else return
      event.preventDefault()
      event.stopPropagation()
    }
    document.addEventListener("keydown", onKey, true)
    return () => {
      document.removeEventListener("keydown", onKey, true)
      if (before instanceof HTMLElement) before.focus({ preventScroll: true })
    }
  }, [open, now, send])
  const pointer = useRef<string | null>(null)
  const id = (at: number) => `page-swipe-row-${at}`
  return (
    <div
      ref={(layer) => {
        parts.current.layer = layer
      }}
      className="page-swipe"
      data-browser-card=""
      data-page-swipe={swipe.kind}
      onPointerDown={(event) => {
        if (!parts.current.list?.contains(event.target as Node)) send({ kind: "closed" })
      }}
      onWheel={(event) => {
        if (event.deltaY)
          send({ kind: "notch", by: event.deltaY > 0 ? 1 : -1, now: now() })
      }}
    >
      <svg
        ref={(drop) => {
          parts.current.drop = drop
        }}
        className="page-swipe-drop"
        aria-hidden="true"
      >
        <path
          ref={(skin) => {
            parts.current.skin = skin
          }}
          className="page-swipe-skin"
        />
        <path
          ref={(arrow) => {
            parts.current.arrow = arrow
          }}
          className="page-swipe-arrow"
        />
      </svg>
      {list ? (
        <div
          ref={(box) => {
            parts.current.list = box
          }}
          className="page-swipe-list"
          role="listbox"
          tabIndex={-1}
          aria-label={list.direction === "back" ? "Pages before" : "Pages after"}
          aria-activedescendant={id(list.at)}
          onPointerLeave={() => {
            pointer.current = null
            send({ kind: "left", now: now() })
          }}
        >
          <div
            ref={(rows) => {
              parts.current.rows = rows
            }}
            className="page-swipe-rows"
          >
            <div
              ref={(light) => {
                parts.current.light = light
              }}
              className="page-swipe-light"
              aria-hidden="true"
            >
              <span
                ref={(fill) => {
                  parts.current.fill = fill
                }}
              />
            </div>
            {list.pages.map((page, at) => (
              <div
                key={at}
                id={id(at)}
                role="option"
                aria-selected={at === list.at}
                className="page-swipe-row"
                onPointerMove={(event) => {
                  const place = `${event.clientX}:${event.clientY}`
                  const first = pointer.current === null
                  const still = pointer.current === place
                  pointer.current = place
                  if (first || still) return
                  if (at !== list.at || !list.over)
                    send({ kind: "hovered", at, now: now() })
                }}
                onClick={() => send({ kind: "chosen", at })}
              >
                <span className="page-swipe-icon">
                  <SiteIcon url={page.url} />
                </span>
                <span className="page-swipe-title">
                  {page.title || hostPath(page.url)}
                </span>
              </div>
            ))}
          </div>
        </div>
      ) : null}
    </div>
  )
}
