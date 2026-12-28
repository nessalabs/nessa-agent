import { type RefObject, useLayoutEffect, useRef, useState } from "react"
import { browserFavicons } from "../../browser/favicon-cache"
import { useBrowserOverlay } from "../../browser/browser-runtime"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import type { ProjectTab } from "../model/project-tabs"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import type { TabPage } from "../model/tab-pages"
import { cardId, hostOf } from "./tab-ids"

export function BrowserTabCard({
  project,
  tab,
  favicon,
  page,
  strip,
  instant,
}: {
  project: string
  tab: ProjectTab | undefined
  favicon: string | null | undefined
  page: TabPage | undefined
  strip: RefObject<HTMLDivElement | null>
  instant: boolean
}) {
  const card = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null)
  const id = tab?.id ?? ""
  useLayoutEffect(() => {
    const anchor = strip.current?.querySelector<HTMLElement>(
      `[data-tab="${CSS.escape(id)}"]`,
    )
    if (!anchor || !card.current) return
    const at = anchor.getBoundingClientRect()
    const width = card.current.offsetWidth
    setPlace({
      left: Math.max(8, Math.min(at.left, innerWidth - width - 8)),
      top: at.bottom + 6,
    })
  }, [id, strip])
  useBrowserOverlay(place !== null, place ? `${place.left},${place.top}` : "")
  if (tab?.kind !== "browser") return null
  const host = hostOf(tab.url) ?? tab.url
  const picture =
    page?.picture && page.picture.url === tab.url ? page.picture.image : null
  const icon =
    favicon !== undefined
      ? favicon
      : URL.canParse(tab.url)
        ? browserFavicons.peek(tab.url)
        : null
  return (
    <PopoverSurface
      ref={card}
      id={cardId(project, tab.id)}
      role="tooltip"
      data-browser-card=""
      data-instant={instant || undefined}
      className="project-tab-card"
      style={
        place
          ? { left: place.left, top: place.top }
          : { left: 0, top: 0, visibility: "hidden" }
      }
    >
      <div className="project-tab-card-text">
        <p className="project-tab-card-title">{tab.title ?? host}</p>
        <p className="project-tab-card-host">
          {icon ? (
            <img alt="" className="browser-tab-favicon" src={icon} draggable={false} />
          ) : (
            <DesktopIcon name="site" />
          )}
          <span>{host}</span>
          {page?.audible ? (
            <DesktopIcon
              name="speaker"
              className="project-tab-card-sound"
              aria-label="Playing sound"
            />
          ) : null}
        </p>
      </div>
      {picture ? (
        <img
          alt=""
          className="project-tab-card-picture"
          src={picture}
          draggable={false}
        />
      ) : null}
    </PopoverSurface>
  )
}
