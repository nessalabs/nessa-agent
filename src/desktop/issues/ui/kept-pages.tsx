import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useReducer,
  useState,
  type ReactNode,
} from "react"
import type { BrowserControls } from "../../browser/browser-view"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { selectPagesToKeep } from "../adapters/store/places-slice"
import {
  type TabPages,
  type TabPageEvent,
  placesPlaying,
  stepTabPages,
} from "../model/tab-pages"
import { BrowserTab } from "./browser-tab"
import { useIssuesSelector } from "./issues-selector"
import { useHeldPages } from "./strip-shown"

interface KeptPagesValue {
  readonly favicons: ReadonlyMap<string, string | null>
  readonly pages: TabPages
  readonly addresses: ReadonlyMap<string, BrowserControls>
  readonly controlsOf: (tab: string) => (controls: BrowserControls | null) => void
  readonly playing: ReadonlySet<string>
  readonly faviconMoved: (tab: string, icon: string | null | undefined) => void
  readonly pageEvent: (event: TabPageEvent) => void
}

const KeptPagesContext = createContext<KeptPagesValue | null>(null)

export function useKeptPages(): KeptPagesValue {
  const kept = useContext(KeptPagesContext)
  if (kept === null) throw new Error("A project page needs KeptPagesProvider around it")
  return kept
}

const quiet: ReadonlySet<string> = new Set()

export function usePlacesPlaying(): ReadonlySet<string> {
  return useContext(KeptPagesContext)?.playing ?? quiet
}

export function PlayingSign() {
  return (
    <DesktopIcon
      name="speaker"
      className="issues-side-playing"
      size={13}
      role="img"
      aria-hidden={false}
      aria-label="Playing sound"
    />
  )
}

export function KeptPagesProvider({ children }: { children: ReactNode }) {
  const open = useIssuesSelector(selectPagesToKeep)
  const [favicons, setFavicons] = useState<ReadonlyMap<string, string | null>>(
    () => new Map(),
  )
  const faviconMoved = useCallback((tab: string, icon: string | null | undefined) => {
    setFavicons((previous) => {
      if (icon === undefined ? !previous.has(tab) : previous.get(tab) === icon)
        return previous
      const next = new Map(previous)
      if (icon === undefined) next.delete(tab)
      else next.set(tab, icon)
      return next
    })
  }, [])
  const [pages, pageEvent] = useReducer(stepTabPages, new Map() as TabPages)
  const [addresses] = useState(() => new Map<string, BrowserControls>())
  const controlsOf = useCallback(
    (tab: string) => (controls: BrowserControls | null) => {
      if (controls) addresses.set(tab, controls)
      else addresses.delete(tab)
    },
    [addresses],
  )
  const playing = useMemo(() => placesPlaying(open, pages), [open, pages])
  const value = useMemo(
    () => ({ favicons, pages, addresses, controlsOf, playing, faviconMoved, pageEvent }),
    [favicons, pages, addresses, controlsOf, playing, faviconMoved],
  )
  return <KeptPagesContext.Provider value={value}>{children}</KeptPagesContext.Provider>
}

export function KeptPages() {
  const open = useIssuesSelector(selectPagesToKeep)
  const held = useHeldPages()
  const { controlsOf, faviconMoved, pageEvent } = useKeptPages()
  return open.map(({ place, tab, parkedKey }) => (
    <BrowserTab
      key={tab.id}
      project={place}
      tab={tab}
      parkedKey={parkedKey}
      ownTab={!held.has(tab.id)}
      onFavicon={faviconMoved}
      onPage={pageEvent}
      controlRef={controlsOf(tab.id)}
    />
  ))
}
