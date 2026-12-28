import {
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
  Suspense,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
} from "react"
import { useDispatch } from "react-redux"
import type { BrowserControls } from "../../browser/browser-view"
import { useBrowserRuntime } from "../../browser/browser-runtime"
import { newTabView } from "../../installed-apps/model/app-views"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { publishBrowserTabs } from "../../../host/window"
import { isMac } from "../../adapters/platform"
import { useKeyBindings } from "../../adapters/key-bindings"
import { chordLabel } from "../../model/keyboard"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { focusInFront, performanceFocusClock } from "../../workspace/adapters/dom/focus"
import { lastInputWasKey } from "../../adapters/last-input"
import { keysReach } from "../../workspace/ui/keys-in-front"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import {
  selectInFront,
  selectWindowWidget,
} from "../../workspace/adapters/store/selectors"
import { type ProjectTab, leadTab, shownFront } from "../model/project-tabs"
import { pagesOf, stripTabs } from "../model/page-panes"
import {
  canParkPane,
  closeTab,
  itemOfPane,
  openArtifactTab,
  parkPane,
  selectTab,
} from "../adapters/store/project-tabs-commands"
import {
  issuesActions,
  selectLibraryOpening,
  selectProjectTabs,
  shownTab as shownTabOf,
} from "../adapters/store/issues-store"
import { useOpenThread } from "./issue-detail"
import { IssuesView, type OpenIssue } from "./issues-view"
import { useFollowProject } from "./issues-context"
import { ProjectChats } from "./project-chats"
import { openTabFrom } from "../adapters/store/link-landing"
import { ProjectHistory } from "./project-history"
import { NewTab } from "./new-tab"
import { LibraryNewTab } from "./library-new-tab"
import { ChatBubble } from "./chat-bubble"
import { canPark, frontParked, heldBrowsers, parkingIn } from "../model/parked-tabs"
import { paneCount, type PaneKey } from "../../split-panes/model/pane-layout"
import { paneItemOf } from "../../workspace/model/pane-item"
import { closePane } from "../../workspace/adapters/store/commands"
import {
  type TabCommand,
  type TabSurface,
  closeKeys,
  parkChord,
  keysFor,
  tabNumberOf,
} from "./tab-keys"
import { type TabPages, stepTabPages } from "../model/tab-pages"
import {
  fileOf,
  LibraryHost,
  loadLibraryPage,
  loadProjectArtifacts,
  useChatOfRow,
  type LibraryArtifact,
} from "../../library"
import { LibraryPlace } from "../../publish"
import { SurfaceBoundary, lazySurface } from "../../lazy/lazy-surface"
import { hasHome, homeOf, projectOfPlace, spaceOf } from "../model/space"
import { channelOfPlace } from "../adapters/store/project-tabs-root"
import { selectAppProjects, selectKeepsChats } from "../adapters/store/places-slice"
import { keepFocusIn } from "./keep-focus"
import { BrowserTab } from "./browser-tab"
import { type WithIssues, useIssuesSelector } from "./issues-selector"
import { isStripless, stripShown, useHeldPages } from "./strip-shown"
import { panelId, tabId } from "./tab-ids"
import { ParkedDock } from "./parked-dock"
import { dragToZone } from "./parked-drag"
import { PaneParkingContext } from "../../workspace/ui/panes/pane-parking"
import { TabStrip } from "./tab-strip"
import "./project-page.css"

const projectArtifacts = lazySurface("Artifacts", loadProjectArtifacts)
const projectHandoffs = lazySurface(
  "Handoffs",
  () => import("../../handovers/ui/handoffs-page"),
)
const libraryPage = lazySurface("Library", loadLibraryPage)
const artifactTab = lazySurface("Artifact", () => import("./artifact-tab"))

function surfaceOf(page: HTMLElement | null): TabSurface {
  return page?.closest("[data-surface]")?.getAttribute("data-surface") === "browser"
    ? "browser"
    : "window"
}

function inFront(root: Parameters<typeof selectInFront>[0]): string {
  const shown = shownTabOf((root as unknown as WithIssues).issues.places)
  return `${shown?.project} ${shown?.tab?.id} ${selectInFront(root)}`
}

function drawsCaret(tab: ProjectTab | undefined, project: string): boolean {
  return tab === undefined
    ? homeOf(project) === "lead"
    : tab.kind === "chat" || tab.kind === "terminal"
}

export function ProjectPage({ project, panes }: { project: string; panes: ReactNode }) {
  const homeless = !hasHome(project)
  const library = homeOf(project) === "library"
  useFollowProject(spaceOf(project).kind === "project" ? project : null)
  const state = useIssuesSelector((root) => selectProjectTabs(root, project))
  const allParked = useIssuesSelector((root) => root.issues.places.parking)
  const parking = useMemo(() => parkingIn(allParked, project), [allParked, project])
  const parked = frontParked(parking)
  const dispatch = useDispatch()
  const shownId = shownFront(state, homeless)?.id ?? leadTab
  const front = parked ? parked.tab : shownFront(state, homeless)
  const held = useHeldPages()
  const strip = useMemo(() => stripTabs(state.tabs, held), [state.tabs, held])
  const focusedPage = useWorkspaceSelector((root) => {
    const item = paneItemOf(selectInFront(root))
    return item?.kind === "page" ? item.pageId : null
  })
  const frontPage = holdsPanes(front) ? focusedPage : null
  const paneDrawn = useWorkspaceSelector(
    ({ workspace }) => pagesOf(workspace.panes)[0] ?? null,
  )
  const pageDrawn = !holdsPanes(front)
    ? null
    : (focusedPage ?? (front?.kind === "browser" ? front.id : paneDrawn))
  const bodyProject = parked ? parked.project : project
  const bodyChannel = useIssuesSelector(
    (root) => projectOfPlace(bodyProject, selectAppProjects(root)) ?? bodyProject,
  )
  const handoffsChannel = useIssuesSelector((root) =>
    channelOfPlace(root as unknown as Parameters<typeof channelOfPlace>[0], bodyProject),
  )
  const keepsChats = useIssuesSelector((root) => selectKeepsChats(root, project))
  const stripless = isStripless(project, strip.length, parking.parked.length, keepsChats)
  useEffect(() => {
    const tabs = heldBrowsers(state.tabs, parking, pageDrawn)
    void publishBrowserTabs(project, tabs)
    return () => {
      void publishBrowserTabs(project, [])
    }
  }, [project, pageDrawn, state.tabs, parking])
  const openTask: OpenIssue = useCallback(
    (issueId, inTab) =>
      dispatch(
        inTab
          ? issuesActions.taskTabOpened({ project, issueId })
          : issuesActions.taskOpened({ project, issueId }),
      ),
    [dispatch, project],
  )
  const toList = useCallback(
    () => dispatch(issuesActions.backToList({ project })),
    [dispatch, project],
  )
  const openThread = useOpenThread(() => undefined)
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
  const addresses = useRef(new Map<string, BrowserControls>())
  const addressRef = useCallback(
    (tab: string) => (controls: BrowserControls | null) => {
      if (controls) addresses.current.set(tab, controls)
      else addresses.current.delete(tab)
    },
    [],
  )
  const chatOf = useChatOfRow()
  const openArtifact = useCallback(
    (row: LibraryArtifact) => {
      const sessionId = chatOf(row)
      dispatch(
        openArtifactTab(project, {
          gatewayId: row.gatewayId,
          ...(sessionId === undefined ? {} : { sessionId }),
          file: fileOf(row),
        }) as never,
      )
    },
    [chatOf, dispatch, project],
  )
  const { keyboard } = useBrowserRuntime()
  const page = useRef<HTMLDivElement>(null)
  const [tabSurface, setTabSurface] = useState<TabSurface>("window")
  useLayoutEffect(() => setTabSurface(surfaceOf(page.current)), [])
  const workspaceDispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  useKeyBindings(
    keysFor(frontPage ? "browser" : (front?.kind ?? "lead"), tabSurface),
    (command: TabCommand, event: globalThis.KeyboardEvent) => {
      const root = page.current
      const now = store.getState()
      if (!root || !keysReach(root, now) || selectWindowWidget(now) !== null) return false
      const number = tabNumberOf(command)
      if (number !== null) {
        const issues = now as unknown as WithIssues
        const ids = stripShown(issues, project)
        if (ids.length === 0) return false
        const id = ids[number - 1]
        if (id === undefined) return
        const chosen = selectProjectTabs(issues, project).tabs.find(
          (tab) => tab.id === id,
        )
        const caret = drawsCaret(chosen, project)
        const before = inFront(now)
        const keep = keepFocusIn(root)
        workspaceDispatch(selectTab(project, id))
        const moved = inFront(store.getState()) !== before
        if (moved || caret) keyboard.takeFromPages()
        if (!caret) keep()
        else focusInFront(document, performanceFocusClock)
      } else if (command === "newTab") dispatch(issuesActions.newTabAdded({ project }))
      else if (command === "parkTab") {
        if (event.repeat) return
        const { panes: split } = now.workspace
        if (split !== null && holdsPanes(front) && paneCount(split) > 1)
          return workspaceDispatch(parkPane(split.focused)) || false
        const shown = shownTabOf((now as unknown as WithIssues).issues.places)
        const tab =
          (shown?.project === project && !shown.parked && shown.tab) || undefined
        if (!canPark(tab)) return false
        dispatch(issuesActions.tabParked({ project, tab: tab.id }))
      } else if (command === "closeTab") {
        if (event.repeat) return
        const shown = shownTabOf((now as unknown as WithIssues).issues.places)
        if (shown === null || shown.project !== project) return false
        const { panes: split } = now.workspace
        if (holdsPanes(shown.tab) && split !== null && paneCount(split) > 1) {
          workspaceDispatch(closePane())
          return
        }
        if (shown.tab === null) return false
        const keep = keepFocusIn(root)
        if (shown.parked) dispatch(issuesActions.parkedClosed({ key: shown.parked.key }))
        else workspaceDispatch(closeTab(project, shown.tab.id))
        keep()
      } else {
        const shown = shownTabOf((now as unknown as WithIssues).issues.places)
        const at = shown?.project === project ? (frontPage ?? shown.tab?.id) : null
        const controls = at ? addresses.current.get(at) : undefined
        if (command === "bookmarkPage") controls?.bookmark?.()
        else controls?.focusAddress()
      }
    },
    { over: true },
  )
  const paneParking = useMemo(
    () => ({
      shortcut: chordLabel(parkChord, isMac),
      offers: (pane: PaneKey) => workspaceDispatch(canParkPane(pane)),
      park: (pane: PaneKey) => void workspaceDispatch(parkPane(pane)),
    }),
    [workspaceDispatch],
  )
  const dragPane = (event: ReactPointerEvent<HTMLElement>) => {
    const target = event.target as HTMLElement
    const handle = target.closest<HTMLElement>("[data-drag-pane]")
    if (!handle || target.closest("button, input, textarea, a, [role='menuitem']")) return
    const pane = Number(handle.dataset.dragPane)
    const carried = workspaceDispatch(itemOfPane(pane))
    if (carried === null || !paneParking.offers(pane)) return
    dragToZone(event, {
      kind: "pane",
      label: handle.querySelector(".workspace-pane-title")?.textContent ?? "",
      zone: "[data-park-zone]",
      landOn: ".project-park",
      onDrop: () => void workspaceDispatch(parkPane(pane, carried)),
    })
  }
  const { listing } = useContext(InstalledAppsContext)
  const space = spaceOf(project)
  const ownNewTab =
    space.kind === "app" &&
    listing.kind === "ready" &&
    newTabView(listing.apps, space.appId) !== undefined
  const appHome =
    front === null
      ? homeOf(project) === "app"
      : front.kind === "view" || (front.kind === "new" && ownNewTab)
  const chatShown = front?.kind === "artifact" && front.chat.shown
  useEffect(() => {
    if (!library || !lastInputWasKey()) return
    const frame = requestAnimationFrame(() => {
      const focused = document.activeElement
      if (focused && focused !== document.body && !focused.closest("[hidden]")) return
      page.current
        ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
        ?.focus({ preventScroll: true })
    })
    return () => cancelAnimationFrame(frame)
  }, [library, shownId, chatShown])
  return (
    <div
      ref={page}
      className="project-page"
      data-project={project}
      data-front={front?.kind ?? "lead"}
      data-parked-front={parked ? "" : undefined}
      data-stripless={stripless ? "" : undefined}
    >
      {stripless ? (
        holdsPanes(front) ? (
          <div className="project-park-spot" data-park-zone="" data-park-spot="">
            <ParkedDock project={project} parking={parking} favicons={favicons} />
          </div>
        ) : null
      ) : (
        <TabStrip
          project={project}
          tabs={strip}
          all={state.tabs}
          held={held}
          front={parked ? "" : shownId}
          parking={parking}
          favicons={favicons}
          pages={pages}
          pageDrawn={pageDrawn !== null}
          prepareFront={() => {
            for (const controls of addresses.current.values()) controls.prepareCover?.()
          }}
          closeChord={chordLabel(closeKeys[tabSurface][0].chord, isMac)}
          tools={
            front?.kind === "artifact" ? <ChatBubble space={project} tab={front} /> : null
          }
        />
      )}
      <div
        className={appHome ? "project-tab-body" : "project-tab-body nessa-inset-panel"}
        role="tabpanel"
        id={panelId(project)}
        aria-labelledby={parked ? undefined : tabId(project, shownId)}
        aria-label={parked ? "Parked" : undefined}
      >
        {library ? (
          <LibrarySurface hidden={front !== null} onOpen={openArtifact} />
        ) : null}
        {front === null && library ? null : front === null && homeless ? (
          <GeneralStart onNew={() => dispatch(issuesActions.newTabAdded({ project }))} />
        ) : appHome ? null : holdsPanes(front) ? (
          <div className="project-chat" onPointerDown={dragPane}>
            <PaneParkingContext value={paneParking}>{panes}</PaneParkingContext>
          </div>
        ) : front.kind === "artifact" ? (
          <SurfaceBoundary place="inline">
            <Suspense fallback={null}>
              <artifactTab.Surface
                key={front.id}
                space={bodyProject}
                tab={front}
                panes={panes}
              />
            </Suspense>
          </SurfaceBoundary>
        ) : front.kind === "new" && library ? (
          <LibraryNewTab key={front.id} space={project} tab={front.id} />
        ) : front.kind === "new" ? (
          <NewTab
            key={front.id}
            project={bodyProject}
            tab={front.id}
            query={front.query}
            controlRef={addressRef(front.id)}
          />
        ) : front.kind === "chats" ? (
          <ProjectChats project={bodyProject} peek={front.peek} panes={panes} />
        ) : front.kind === "artifacts" && library ? (
          <LibrarySurface key="artifacts" hidden={false} onOpen={openArtifact} />
        ) : front.kind === "artifacts" ? (
          <SurfaceBoundary place="inline">
            <Suspense fallback={null}>
              <projectArtifacts.Surface project={bodyChannel} openAlone={openArtifact} />
            </Suspense>
          </SurfaceBoundary>
        ) : front.kind === "tasks" ? (
          <IssuesView
            key={`tasks-${bodyProject}`}
            project={bodyProject}
            page={front.page}
            onOpenPage={openTask}
            onClosePage={toList}
            onOpenThread={openThread}
          />
        ) : front.kind === "task" ? (
          <IssuesView
            key={front.id}
            project={bodyProject}
            page={front.issueId}
            onOpenPage={openTask}
            onClosePage={toList}
            onOpenThread={openThread}
          />
        ) : front.kind === "handoffs" ? (
          <SurfaceBoundary place="inline">
            <Suspense fallback={null}>
              <projectHandoffs.Surface channel={handoffsChannel} />
            </Suspense>
          </SurfaceBoundary>
        ) : front.kind === "history" ? (
          <ProjectHistory
            onOpen={(url) => workspaceDispatch(openTabFrom(project, { url }))}
          />
        ) : null}
        {[
          ...state.tabs.map((tab) => ({ tab, project, parkedKey: undefined })),
          ...parking.parked.map((each) => ({
            tab: each.tab,
            project: each.project,
            parkedKey: each.key,
          })),
        ].map(({ tab, project: home, parkedKey: key }) =>
          tab.kind === "browser" ? (
            <BrowserTab
              key={tab.id}
              project={home}
              tab={tab}
              parkedKey={key}
              ownTab={!held.has(tab.id)}
              onFavicon={faviconMoved}
              onPage={pageEvent}
              controlRef={addressRef(tab.id)}
            />
          ) : null,
        )}
      </div>
    </div>
  )
}

function LibrarySurface({
  hidden,
  onOpen,
}: {
  hidden: boolean
  onOpen: (row: LibraryArtifact) => void
}) {
  const dispatch = useWorkspaceDispatch()
  const opening = useWorkspaceSelector(selectLibraryOpening) ?? undefined
  const openingTaken = useCallback(
    () => void dispatch(issuesActions.libraryOpeningTaken()),
    [dispatch],
  )
  const host = useMemo(
    () => ({ openTab: onOpen, shown: !hidden, opening, openingTaken }),
    [onOpen, hidden, opening, openingTaken],
  )
  return (
    <div className="library-home" hidden={hidden}>
      <LibraryHost.Provider value={host}>
        <SurfaceBoundary place="inline">
          <Suspense fallback={null}>
            <LibraryPlace>
              <libraryPage.Surface />
            </LibraryPlace>
          </Suspense>
        </SurfaceBoundary>
      </LibraryHost.Provider>
    </div>
  )
}

function holdsPanes(
  front: ProjectTab | null,
): front is Extract<ProjectTab, { kind: "chat" | "terminal" | "browser" }> | null {
  return (
    front === null ||
    front.kind === "chat" ||
    front.kind === "terminal" ||
    front.kind === "browser"
  )
}

function GeneralStart({ onNew }: { onNew: () => void }) {
  return (
    <div className="project-general-start">
      <p>Nothing open</p>
      <button type="button" className="project-general-new" onClick={onNew}>
        <DesktopIcon name="add" size={14} />
        New tab
      </button>
    </div>
  )
}
