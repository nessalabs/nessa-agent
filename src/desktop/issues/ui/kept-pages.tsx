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
import { selectPagesToKeep } from "../adapters/store/places-slice"
import { type TabPages, stepTabPages } from "../model/tab-pages"
import { BrowserTab } from "./browser-tab"
import { useIssuesSelector } from "./issues-selector"
import { useHeldPages } from "./strip-shown"

interface KeptPagesValue {
  readonly favicons: ReadonlyMap<string, string | null>
  readonly pages: TabPages
  readonly addresses: ReadonlyMap<string, BrowserControls>
  readonly controlsOf: (tab: string) => (controls: BrowserControls | null) => void
}

const KeptPagesContext = createContext<KeptPagesValue | null>(null)

export function useKeptPages(): KeptPagesValue {
  const kept = useContext(KeptPagesContext)
  if (kept === null) throw new Error("A project page needs KeptPages around it")
  return kept
}

export function KeptPages({ children }: { children: ReactNode }) {
  const open = useIssuesSelector(selectPagesToKeep)
  const held = useHeldPages()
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
  const value = useMemo(
    () => ({ favicons, pages, addresses, controlsOf }),
    [favicons, pages, addresses, controlsOf],
  )
  return (
    <KeptPagesContext.Provider value={value}>
      {children}
      {open.map(({ place, tab, parkedKey }) => (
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
      ))}
    </KeptPagesContext.Provider>
  )
}
