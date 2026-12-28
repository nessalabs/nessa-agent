import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useReducer,
  useRef,
  useState,
  type PointerEvent,
} from "react"
import { createPortal } from "react-dom"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { BookmarkButton } from "../../browser/bookmark-button"
import { bookmarkAddress } from "../../browser/model/bookmarks"
import { useBrowserOverlay } from "../../browser/browser-runtime"
import { SiteIcon } from "../../browser/site-icon"
import { placeTooltip } from "../../model/tooltip-placement"
import { IconButton } from "../../ui/icon-button"
import { cloudAddressOf } from "../model/general-tabs"
import type { BrowserTab } from "../model/project-tabs"
import { noCard, stepCard, tabCard } from "../model/tab-card"
import { hostOf } from "./tab-ids"

const restMs = 1_500
const graceMs = 160

type RowEvents = {
  onPointerEnter: (event: PointerEvent<HTMLElement>) => void
  onPointerLeave: () => void
}

export interface PageRowHover {
  row(space: string): RowEvents
  press(): void
}

export interface PageRowShown {
  readonly space: string
  readonly page: BrowserTab
  readonly anchor: HTMLElement
  readonly instant: boolean
  readonly events: { onPointerEnter: () => void; onPointerLeave: () => void }
  readonly onHold: (held: boolean, pointed: () => boolean) => void
}

export function usePageRowCard(pageOf: (space: string) => BrowserTab | null): {
  readonly hover: PageRowHover
  readonly shown: PageRowShown | null
} {
  const [card, step] = useReducer(stepCard, noCard)
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  const [instant, setInstant] = useState(false)
  const grace = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const held = useRef(false)
  const stay = () => clearTimeout(grace.current)
  const leaveSoon = () => {
    stay()
    if (held.current) return
    if (card.kind === "wait") return step({ kind: "leave" })
    grace.current = setTimeout(() => step({ kind: "leave" }), graceMs)
  }
  useEffect(() => stay, [])
  const space = card.kind === "idle" ? null : card.tab
  const page = space === null ? null : pageOf(space)
  if (space !== null && page === null) step({ kind: "gone", tab: space })
  useEffect(() => {
    if (card.kind === "wait") {
      const tab = card.tab
      const timer = setTimeout(() => {
        setInstant(false)
        step({ kind: "elapse", tab })
      }, restMs)
      return () => clearTimeout(timer)
    }
    if (card.kind === "idle" && card.warm) {
      const timer = setTimeout(() => step({ kind: "cool" }), tabCard.warmMs)
      return () => clearTimeout(timer)
    }
  }, [card])
  const onHold = useCallback((next: boolean, pointed: () => boolean) => {
    held.current = next
    clearTimeout(grace.current)
    if (next) return
    grace.current = setTimeout(() => {
      if (!pointed()) step({ kind: "leave" })
    }, graceMs)
  }, [])
  return {
    hover: {
      row: (at) => ({
        onPointerEnter: ({ currentTarget, pointerType, buttons }) => {
          if (held.current || pointerType === "touch" || buttons !== 0) return
          if (pageOf(at) === null) return
          stay()
          if (at === space) return
          setAnchor(currentTarget)
          setInstant(card.warm)
          step({ kind: "enter", tab: at, front: "" })
        },
        onPointerLeave: leaveSoon,
      }),
      press: () => {
        stay()
        step({ kind: "select" })
      },
    },
    shown:
      card.kind === "shown" && page && anchor
        ? {
            space: card.tab,
            page,
            anchor,
            instant,
            events: {
              onPointerEnter: stay,
              onPointerLeave: leaveSoon,
            },
            onHold,
          }
        : null,
  }
}

export function PageRowCard({
  shown: { space, page, anchor, instant, events, onHold },
  pinned,
  onPin,
  onAsk,
}: {
  shown: PageRowShown
  pinned: boolean
  onPin: (space: string, pinned: boolean) => void
  onAsk: (space: string, url: string) => void
}) {
  const card = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null)
  useLayoutEffect(() => {
    if (!card.current) return
    const spot = placeTooltip(
      anchor.getBoundingClientRect(),
      { width: card.current.offsetWidth, height: card.current.offsetHeight },
      { width: innerWidth, height: innerHeight },
      { prefer: "right" },
    )
    setPlace({ left: spot.x, top: spot.y })
  }, [anchor])
  useBrowserOverlay(place !== null, place ? `${place.left},${place.top}` : "")
  const host = hostOf(page.url) ?? page.url
  const title = page.title ?? host
  return createPortal(
    <PopoverSurface
      ref={card}
      role="group"
      aria-label={title}
      data-browser-card=""
      data-instant={instant || undefined}
      className="project-tab-card page-row-card"
      style={place ?? { left: 0, top: 0, visibility: "hidden" }}
      {...events}
    >
      <div className="project-tab-card-text">
        <p className="project-tab-card-title">{title}</p>
        <p className="project-tab-card-host">
          <SiteIcon url={page.url} />
          <span>{host}</span>
        </p>
      </div>
      <div className="page-row-card-actions">
        <IconButton
          icon={pinned ? "unpin" : "pin"}
          label={pinned ? "Unpin" : "Pin"}
          onClick={() => onPin(space, !pinned)}
        />
        <BookmarkButton
          url={bookmarkAddress(page.url, cloudAddressOf(page))}
          title={page.title ?? null}
          onShown={(held) => onHold(held, () => card.current?.matches(":hover") === true)}
        />
        <IconButton
          icon="newSession"
          label="Ask about this page"
          onClick={() => onAsk(space, cloudAddressOf(page) ?? page.url)}
        />
      </div>
    </PopoverSurface>,
    document.body,
  )
}
