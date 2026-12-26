import {
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type ReactNode,
  type Ref,
} from "react"
import { RotateCw } from "lucide-react"
import { IconButton } from "../ui/icon-button"
import { DesktopIcon } from "../ui/icons/icon-provider"
import { BookmarkButton, type BookmarkControls } from "./bookmark-button"
import { AddressBar, type AddressControls } from "./address-bar"
import { listHistory, noteSampleVisit, searchHistory } from "./browser-everyday"
import type { BrowserControls } from "./browser-surface"
import type { BrowserBar, BrowserLocation } from "./browser-view"
import { engineLabel, templateOf, useSearchEngine } from "./search-engine"
import { shownAddress } from "./address-rows"
import { noTint, stepTint } from "./model/page-tint"
import { pageTintProps } from "./page-tint-props"
import { samplePageColor } from "./sample-journal"
import "./browser-view.css"

type Stop = { url: string; title: string | null }

export function SampleBrowser({
  initialUrl,
  initialTitle,
  active,
  controlRef,
  onLocationChange,
  onAsk,
  className,
  peek = false,
  trailing,
  bar,
}: {
  initialUrl: string
  initialTitle: string | null
  active: boolean
  controlRef?: Ref<BrowserControls>
  onLocationChange: (location: BrowserLocation) => void
  onAsk?: (query: string) => void
  className?: string
  peek?: boolean
  trailing?: ReactNode
  bar?: BrowserBar
}) {
  const [engine] = useSearchEngine()
  const [stops, setStops] = useState<{ list: Stop[]; at: number }>({
    list: initialUrl ? [{ url: initialUrl, title: initialTitle }] : [],
    at: initialUrl ? 0 : -1,
  })
  const address = useRef<AddressControls>(null)
  const bookmark = useRef<BookmarkControls>(null)
  useImperativeHandle(controlRef, () => ({
    focusAddress: () => address.current?.edit(),
    bookmark: () => bookmark.current?.open(),
  }))
  useEffect(() => {
    if (!initialUrl && active) address.current?.edit()
  }, [initialUrl, active])
  const here = stops.list[stops.at] ?? null
  const show = (stop: Stop) =>
    onLocationChange({ url: stop.url, title: stop.title, favicon: null, audible: false })
  const go = async (url: string) => {
    const known = (await listHistory(url))?.rows.find((row) => row.url === url)
    const title = known?.title || titleOf(url)
    const stop = { url, title }
    noteSampleVisit(url, title)
    setStops((now) => ({
      list: [...now.list.slice(0, now.at + 1), stop],
      at: now.at + 1,
    }))
    show(stop)
  }
  const travel = (step: number) =>
    setStops((now) => {
      const at = now.at + step
      const stop = now.list[at]
      if (!stop) return now
      show(stop)
      return { ...now, at }
    })
  const tint = pageTintProps(
    here
      ? stepTint(noTint, {
          kind: "read",
          url: here.url,
          color: samplePageColor(here.url),
          cause: "clock",
        })
      : noTint,
  )
  const { host, rest } = here
    ? shownAddress(here.url, here.title)
    : { host: "", rest: "" }
  return (
    <section
      className={["workspace-browser", className].filter(Boolean).join(" ")}
      hidden={!active}
    >
      <div className="workspace-browser-toolbar" {...tint} {...bar}>
        <IconButton
          icon="back"
          label="Back"
          className="workspace-browser-travel"
          disabled={stops.at <= 0}
          onClick={() => travel(-1)}
        />
        <IconButton
          icon="forward"
          label="Forward"
          className="workspace-browser-travel"
          disabled={stops.at >= stops.list.length - 1}
          onClick={() => travel(1)}
        />
        <IconButton
          icon={<RotateCw />}
          label="Reload"
          className="workspace-browser-travel workspace-browser-reload"
          disabled={!here}
          onClick={() => undefined}
        />
        <AddressBar
          controlRef={address}
          url={here?.url ?? ""}
          title={here?.title ?? null}
          favicon={null}
          template={templateOf(engine)}
          engine={engineLabel(engine)}
          placeholder="Search or enter a web address"
          find={async (query) =>
            query
              ? ((await searchHistory("sample", query))?.visits ?? [])
              : ((await listHistory(""))?.rows ?? [])
          }
          onGo={(url) => void go(url)}
          {...(onAsk ? { onAsk } : {})}
        >
          {peek ? null : (
            <span className="workspace-browser-actions">
              <BookmarkButton
                controlRef={bookmark}
                url={here?.url ?? ""}
                title={here?.title ?? null}
                active={active}
              />
              <IconButton icon="downloads" label="Downloads" onClick={() => undefined} />
              <IconButton
                icon="privateBrowsing"
                label="Private browsing"
                onClick={() => undefined}
              />
            </span>
          )}
        </AddressBar>
        {trailing}
      </div>
      <div className="workspace-browser-page workspace-browser-sample" {...tint}>
        {here ? (
          <>
            <DesktopIcon name="site" size={22} />
            <p className="workspace-browser-sample-title">{rest || host}</p>
            <p className="workspace-browser-sample-host">{host}</p>
            <p className="workspace-browser-sample-note">
              The live page draws here in the app.
            </p>
          </>
        ) : null}
      </div>
    </section>
  )
}

function titleOf(url: string): string {
  if (!URL.canParse(url)) return url
  const at = new URL(url)
  const query = at.searchParams.get("q")
  if (query && at.pathname.includes("search")) return `${query} - Search`
  return at.host.replace(/^www\./, "")
}
