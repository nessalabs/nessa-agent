import {
  createContext,
  useContext,
  useEffect,
  useLayoutEffect,
  useCallback,
  useMemo,
  useReducer,
  useRef,
  type Dispatch,
  type ReactNode,
} from "react"
import { coverRegion } from "../../../ui/cover"
import { IconButton } from "../../../ui/icon-button"
import type { DesktopIconRole } from "../../../ui/icons"
import { focusInFront, performanceFocusClock } from "../../adapters/dom/focus"
import { desktopEventBus } from "../../../adapters/desktop-event-bus"
import type { LibraryOpening } from "../../../library/open-library"
import { useWorkspaceStore } from "../../adapters/store/hooks"
import { selectChannelCreation, selectInFront } from "../../adapters/store/selectors"
import { sameContent } from "../../application/workspace-state"
import { chatInFrontWent, projectChosen } from "../../application/usecases/navigation"
import {
  initialSidebarView,
  nextSidebarView,
  onPageView,
  pageNames,
  sidebarPlaces,
  type SidebarPlaceId,
  type SidebarViewEvent,
  type SidebarViewState,
} from "../../model/sidebar-view"
import type { AppViewEntry } from "../../model/app-view"
import { useKeptApps } from "./kept-apps"
import {
  AppContent,
  PaneViews,
  useAppContent,
  type AppContentRenderer,
} from "../app-content"
import { SidebarRow } from "../source-list/sidebar-row"
import "./sidebar-view.css"
import { appName } from "../../../installed-apps/model/app-name"

export function useSidebarViewState(
  dockPanel: () => void,
  libraryPlace?: (at?: LibraryOpening) => void,
  appPlace?: (appId: string) => void,
): SidebarView {
  const [state, dispatchView] = useReducer(nextSidebarView, initialSidebarView)
  const store = useWorkspaceStore()
  const places = onPageView(state)
  const sent = useRef(state)
  const dispatch = useCallback(
    (asked: SidebarViewEvent) => {
      const elsewhere =
        libraryPlace !== undefined && asked.type === "showLibrary"
          ? () => libraryPlace(asked.at)
          : appPlace !== undefined && asked.type === "showApp"
            ? () => appPlace(asked.appId)
            : null
      const event: SidebarViewEvent = elsewhere ? { type: "workspaceMoved" } : asked
      const next = nextSidebarView(sent.current, event)
      if (
        event.type === "workspaceMoved" &&
        onPageView(sent.current) &&
        !onPageView(next)
      )
        dockPanel()
      sent.current = next
      dispatchView(event)
      elsewhere?.()
    },
    [dockPanel, libraryPlace, appPlace],
  )
  useEffect(() => {
    if (!places) return
    let held = store.getState()
    return store.subscribe(() => {
      const now = store.getState()
      const before = held
      held = now
      if (
        (selectInFront(now) !== selectInFront(before) &&
          !chatInFrontWent(now.workspace, before.workspace)) ||
        projectChosen(now.workspace, before.workspace) ||
        !sameContent(now.workspace.content, before.workspace.content) ||
        selectChannelCreation(now) !== selectChannelCreation(before)
      )
        dispatch({ type: "workspaceMoved" })
    })
  }, [store, places, dispatch])
  useEffect(() => {
    const stopWorkspace = desktopEventBus.on("show-workspace", () => {
      dispatch({ type: "workspaceMoved" })
    })
    const stopPlace = desktopEventBus.on("open-place", (place) => {
      dispatch({ type: "pick", place })
    })
    const stopLibrary = desktopEventBus.on("open-library", (at) => {
      dispatch({ type: "showLibrary", at: { ...at } })
    })
    const stopApp = desktopEventBus.on("open-app", (appId) => {
      dispatch({ type: "showApp", appId })
    })
    return () => {
      stopWorkspace()
      stopPlace()
      stopLibrary()
      stopApp()
    }
  }, [dispatch])
  return useMemo(() => ({ state, dispatch }), [state, dispatch])
}

export interface SidebarView {
  readonly state: SidebarViewState
  readonly dispatch: Dispatch<SidebarViewEvent>
}

const SidebarViewContext = createContext<SidebarView | null>(null)

export function SidebarViewProvider({
  value,
  children,
}: {
  value: SidebarView
  children: ReactNode
}) {
  return (
    <SidebarViewContext.Provider value={value}>{children}</SidebarViewContext.Provider>
  )
}

export function useSidebarView(): SidebarView | null {
  return useContext(SidebarViewContext)
}

export function usePageInFront(): boolean {
  const view = useSidebarView()
  return view !== null && onPageView(view.state)
}

export type PageId = SidebarPlaceId | "shared" | "library" | "handoffs" | "app"

const PlaceContent = createContext<Readonly<Partial<Record<PageId, ReactNode>>>>({})
const MountedAppIds = createContext<readonly string[] | undefined>(undefined)
export const useMountedAppIds = () => useContext(MountedAppIds)
const TopRows = createContext<ReactNode>(null)
const noPaneViews: readonly AppViewEntry[] = []

export type PlaceAttention = Readonly<Partial<Record<SidebarPlaceId, number>>>

const Attention = createContext<PlaceAttention>({})

export function PlaceAttentionProvider({
  attention,
  children,
}: {
  attention: PlaceAttention
  children: ReactNode
}) {
  return <Attention.Provider value={attention}>{children}</Attention.Provider>
}

function useAttention(): { readonly waiting: boolean; readonly label: string } {
  const attention = useContext(Attention)
  const named = sidebarPlaces.filter((place) => (attention[place.id] ?? 0) > 0)
  return {
    waiting: named.length > 0,
    label: named.map((place) => `${place.name} needs you`).join(", "),
  }
}

const attentionLabels: Record<SidebarPlaceId, (count: number) => string> = {
  devices: (count) =>
    count === 1 ? "1 phone wants to connect" : `${count} phones want to connect`,
  github: (count) => (count === 1 ? "1 open GitHub item" : `${count} open GitHub items`),
}

export function PlaceContentProvider({
  views,
  appView = null,
  paneViews = noPaneViews,
  mountedAppIds,
  rows = null,
  children,
}: {
  views: Readonly<Partial<Record<PageId, ReactNode>>>
  appView?: AppContentRenderer | null
  paneViews?: readonly AppViewEntry[]
  mountedAppIds?: readonly string[]
  rows?: ReactNode
  children: ReactNode
}) {
  return (
    <PlaceContent.Provider value={views}>
      <AppContent.Provider value={appView}>
        <PaneViews.Provider value={paneViews}>
          <MountedAppIds.Provider value={mountedAppIds}>
            <TopRows.Provider value={rows}>{children}</TopRows.Provider>
          </MountedAppIds.Provider>
        </PaneViews.Provider>
      </AppContent.Provider>
    </PlaceContent.Provider>
  )
}

export function SidebarTopRows() {
  return <>{useContext(TopRows)}</>
}

const placeIcons: Record<SidebarPlaceId, DesktopIconRole> = {
  devices: "device",
  github: "repositories",
}

export function SidebarViewToggle({ view }: { view: SidebarView }) {
  const places = view.state.view === "places"
  const attention = useAttention()
  const flagged = attention.waiting && !places
  return (
    <IconButton
      className="sidebar-view-toggle"
      data-view={view.state.view}
      data-attention={flagged || undefined}
      tooltipSide="above"
      label={
        places
          ? "Show tasks"
          : flagged
            ? `Show places (${attention.label})`
            : "Show places"
      }
      aria-pressed={places}
      onClick={() => view.dispatch({ type: "flip" })}
      icon={
        <svg
          viewBox="0 0 24 24"
          width="16"
          height="16"
          aria-hidden="true"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinejoin="round"
        >
          <rect className="tile-a" x="4" y="4" width="6.5" height="6.5" rx="1.8" />
          <rect className="tile-b" x="13.5" y="4" width="6.5" height="6.5" rx="1.8" />
          <rect className="tile-c" x="4" y="13.5" width="6.5" height="6.5" rx="1.8" />
          <rect className="tile-d" x="13.5" y="13.5" width="6.5" height="6.5" rx="1.8" />
        </svg>
      }
    />
  )
}

export function PlacesList({ view }: { view: SidebarView }) {
  const attention = useContext(Attention)
  return (
    <div className="workspace-sidebar-scroll sidebar-places">
      <nav aria-label="Places">
        <div className="workspace-section-head">
          <span className="sidebar-places-head">Places</span>
        </div>
        <ul role="list">
          {sidebarPlaces.map((place) => (
            <SidebarRow
              key={place.id}
              className="sidebar-place"
              icon={placeIcons[place.id]}
              label={place.name}
              active={view.state.place === place.id}
              current={view.state.place === place.id}
              badge={attention[place.id] || undefined}
              badgeTone="needs"
              badgeLabel={attentionLabels[place.id](attention[place.id] ?? 0)}
              onClick={() => view.dispatch({ type: "pick", place: place.id })}
            />
          ))}
        </ul>
      </nav>
    </div>
  )
}

const besideTheSidebar = ".workspace-content, .workspace-overview-layer, .workspace-panel"

export function PlaceView() {
  const view = useSidebarView()
  const views = useContext(PlaceContent)
  const appView = useAppContent()
  const mountedAppIds = useMountedAppIds()
  const activeAppId =
    view?.state.view === "app" ? (view.state.appId ?? undefined) : undefined
  const liveApps = useKeptApps(activeAppId, mountedAppIds)

  const activePlace =
    view?.state.view === "shared" ? (
      <PlacePage place="shared">{views.shared}</PlacePage>
    ) : view?.state.view === "library" ? (
      <PlacePage place="library">{views.library}</PlacePage>
    ) : view?.state.view === "handoffs" ? (
      <PlacePage place="handoffs">{views.handoffs}</PlacePage>
    ) : view?.state.view === "places" ? (
      <PlacePage place={view.state.place}>{views[view.state.place]}</PlacePage>
    ) : null

  if (!activePlace && liveApps.length === 0) return null
  return (
    <>
      {activePlace}
      {liveApps.map((appId) => (
        <PlacePage
          key={appId}
          place="app"
          label={appName(appId)}
          active={activeAppId === appId}
        >
          {appView?.({ appId, place: "sidebar" })}
        </PlacePage>
      ))}
    </>
  )
}

function PlacePage({
  place,
  label,
  active = true,
  children,
}: {
  place: PageId
  label?: string
  active?: boolean
  children: ReactNode
}) {
  const layer = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    if (!active) return
    const workspace = layer.current?.closest(".workspace")
    if (!workspace) return
    const coverings = [...workspace.querySelectorAll<HTMLElement>(besideTheSidebar)].map(
      (region) => coverRegion(region),
    )
    return () => coverings.forEach((covering) => covering.release())
  }, [active])
  useLayoutEffect(() => {
    if (active) return
    const held = document.activeElement
    if (!(held instanceof HTMLElement) || !layer.current?.contains(held)) return
    held.blur()
    return focusInFront(document, performanceFocusClock)
  }, [active])
  const name =
    label ??
    (place === "shared" || place === "library" || place === "handoffs"
      ? pageNames[place]
      : (sidebarPlaces.find((entry) => entry.id === place)?.name ?? place))
  if (!active) {
    return (
      <section
        ref={layer}
        className="place-view"
        data-place={place}
        aria-label={name}
        hidden
        inert
        aria-hidden="true"
      >
        {children}
      </section>
    )
  }
  return (
    <section
      ref={layer}
      className="place-view"
      data-cover="place-view"
      data-flip="slide"
      data-flip-id="place-view"
      data-place={place}
      aria-label={name}
    >
      {children}
    </section>
  )
}
