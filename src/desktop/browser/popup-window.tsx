import {
  useCallback,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react"
import {
  previewPane,
  type BrowserPage,
  type PopupAct,
  type PopupWindow,
} from "../../host/window"
import { DesktopIcon } from "../ui/icons/icon-provider"
import { IconButton } from "../ui/icon-button"
import { shownAddress } from "./address-rows"
import { browserPlace } from "./browser-viewport"
import { useBrowserOverlay } from "./browser-runtime"
import { PageCoverImage } from "./page-cover-image"
import { usePageCover, type CoveredView } from "./use-page-cover"
import "./address-bar.css"
import "./popup-window.css"

const placeMs = 100
const ticksPerRead = 8

export type PopupSite = Pick<BrowserPage, "url" | "favicon"> & { title: string | null }

const nothingYet: PopupSite = { url: "", favicon: null, title: null }

const isSite = (url: string) => /^https?:/.test(url)

export function PopupWindowFrame({
  page,
  popup,
  active,
}: {
  page: () => string | null
  popup: PopupWindow
  active: boolean
}) {
  const { id } = popup
  const slot = useRef<HTMLDivElement>(null)
  const shown = useRef(active)
  const at = useRef("")
  const generation = useRef(0)
  const [site, setSite] = useState<PopupSite>(nothingYet)
  const [owner] = useState(page)
  const act = useCallback(
    (what: PopupAct) =>
      owner
        ? previewPane(owner, { kind: "popup", id, act: what })
        : Promise.resolve(null),
    [id, owner],
  )
  const [covered] = useState<CoveredView>(() => ({
    key: () => (owner ? `${owner}/popup:${id}` : null),
    shown: () => shown.current,
    settled: () => true,
    url: () => at.current,
    generation: () => generation.current,
    snapshot: async () => {
      const taken = await act({ kind: "snapshot" })
      if (taken) sawRef.current(taken)
      return taken
    },
    place: (_, bounds) => act({ kind: "place", bounds }),
  }))
  const cover = usePageCover(slot, covered)
  const { step, follow, replace, reset } = cover
  const saw = useCallback(
    (page: BrowserPage) => {
      if (page.url !== at.current) {
        at.current = page.url
        generation.current++
        step({ kind: "moved", generation: generation.current })
      }
      setSite((before) => {
        const same = before.url === page.url
        const favicon = page.faviconSettled ? page.favicon : same ? before.favicon : null
        const title = page.title ?? (same ? before.title : null)
        return same && before.favicon === favicon && before.title === title
          ? before
          : { url: page.url, favicon, title }
      })
    },
    [step],
  )
  const sawRef = useRef(saw)
  useBrowserOverlay(active, `${id}`)
  useLayoutEffect(() => {
    shown.current = active
    if (!active) return
    let stopped = false
    let timer: ReturnType<typeof setTimeout>
    let ticksUntilRead = 0
    replace()
    const tick = async () => {
      if (stopped || !slot.current) return
      const unseen = slot.current.closest("[data-browser-held]") !== null
      await follow(unseen ? null : browserPlace(slot.current)).catch(replace)
      if (!stopped && ticksUntilRead-- <= 0) {
        ticksUntilRead = ticksPerRead - 1
        const page = await act({ kind: "read" }).catch(() => null)
        if (page && !stopped) saw(page)
      }
      if (!stopped) timer = setTimeout(tick, placeMs)
    }
    void tick()
    return () => {
      stopped = true
      clearTimeout(timer)
      shown.current = false
      reset()
      void act({ kind: "place", bounds: null }).catch(() => undefined)
    }
  }, [act, active, follow, replace, reset, saw])

  return (
    <PopupFrame
      popup={popup}
      site={site}
      onClose={() => void act({ kind: "close" }).catch(() => undefined)}
    >
      <div ref={slot} className="browser-popup-page">
        <PageCoverImage {...cover} />
      </div>
    </PopupFrame>
  )
}

export function PopupFrame({
  popup: { id, size },
  site,
  onClose,
  children,
}: {
  popup: PopupWindow
  site: PopupSite
  onClose: () => void
  children: ReactNode
}) {
  const name = useId()
  const known = isSite(site.url)
  const { host, rest } = shownAddress(site.url, site.title)
  return (
    <div
      role="dialog"
      aria-labelledby={name}
      data-popup-window={id}
      className="browser-popup-layer"
      onContextMenu={(event) => {
        event.preventDefault()
        event.stopPropagation()
      }}
      style={
        size
          ? ({
              "--popup-width": `${size.width}px`,
              "--popup-height": `${size.height}px`,
            } as CSSProperties)
          : undefined
      }
    >
      <div className="browser-popup">
        <div className="browser-popup-bar">
          <div id={name} className="browser-popup-address" data-url={site.url}>
            {known ? (
              <>
                {site.favicon ? (
                  <img className="browser-address-favicon" src={site.favicon} alt="" />
                ) : (
                  <DesktopIcon name="site" size={14} />
                )}
                <span className="browser-popup-host">
                  <bdi>{host}</bdi>
                </span>
                {rest ? <span className="browser-address-rest">/ {rest}</span> : null}
              </>
            ) : (
              <span className="browser-address-rest">Loading…</span>
            )}
          </div>
          <IconButton icon="close" label="Close window" onClick={onClose} />
        </div>
        {children}
      </div>
    </div>
  )
}
