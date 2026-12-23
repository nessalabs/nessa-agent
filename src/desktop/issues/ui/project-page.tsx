import { labAgents } from "../../../agents/vendors/icon-lab-marks"
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useReducer,
  useRef,
  useMemo,
  useState,
  useSyncExternalStore,
  Suspense,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
} from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { useDispatch } from "react-redux"
import { createPortal } from "react-dom"
import type { IssueCard } from "@nessa/client"
import {
  BrowserView,
  type BrowserControls,
  type BrowserLocation,
  type BrowserPicture,
} from "../../browser/browser-view"
import { agentTabActive, subscribeAgentTabs } from "../../browser/agent-activity"
import { browserFavicons } from "../../browser/favicon-cache"
import { useBrowserOverlay } from "../../browser/overlay-hold"
import { hasNativeHost, publishBrowserTabs } from "../../../host/window"
import { isMac } from "../../adapters/platform"
import { shortcutOf, useKeyBindings } from "../../adapters/key-bindings"
import { chordLabel } from "../../model/keyboard"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { tooltip } from "../../ui/tooltip"
import { previewLink } from "../../workspace/adapters/store/link-commands"
import { keysReach } from "../../workspace/ui/keys-in-front"
import { useCloudBrowserSource } from "../../workspace/ui/chrome/cloud-browser-source"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import {
  selectInFront,
  selectWindowWidget,
} from "../../workspace/adapters/store/selectors"
import { shownStatus } from "../model/issue-copy"
import {
  leadTab,
  portable,
  shownFront,
  type BrowserTab as BrowserTabEntry,
  type ProjectTab,
} from "../model/project-tabs"
import { leadOf, selectHeldPages } from "../adapters/store/project-tabs-root"
import { pageTabOf } from "../adapters/store/places-slice"
import { fullIndex, pagesOf, stripTabs, type HeldPages } from "../model/page-panes"
import {
  askInNewChat,
  closeTab,
  selectTab,
  spinOffTab,
  unparkTab,
} from "../adapters/store/project-tabs-commands"
import { SampleBrowser } from "../../browser/sample-browser"
import { projectMockOn } from "../../model/project-mock"
import {
  issuesActions,
  selectProjectCopy,
  selectProjectTabs,
  shownTab as shownTabOf,
  type IssuesState,
} from "../adapters/store/issues-store"
import { PlaceGlyph, StatusRing } from "./issue-glyphs"
import { useOpenThread } from "./issue-detail"
import { IssuesView, type OpenIssue } from "./issues-view"
import { useFollowProject } from "./issues-context"
import { AppFace, faceKey, projectFace, type FaceKind } from "../../ui/app-face/app-face"
import type { WorkspaceState } from "../../workspace/application/workspace-state"
import { agentOf } from "../../workspace/model/workspace-index"
import { ProjectChats } from "./project-chats"
import { ProjectHistory } from "./project-history"
import { fitWidth, heldAfterClose, shownWidth, tabWidth } from "../model/tab-width"
import { NewTab } from "./new-tab"
import {
  frontParked,
  parkingIn,
  type ParkedTab,
  type Parking,
  canPark,
  heldBrowsers,
} from "../model/parked-tabs"
import { panesOf, type PaneLayout } from "../../split-panes/model/pane-layout"
import { appName } from "../../installed-apps/model/app-name"
import { viewTitle } from "../../installed-apps/model/app-views"
import { usePaneViews } from "../../workspace/ui/app-content"
import { pageItem, paneItemKey, paneItemOf } from "../../workspace/model/pane-item"
import { closePane, focusPane } from "../../workspace/adapters/store/commands"
import { headerBar } from "../../workspace/ui/panes/header-bar"
import { ClosePaneButton } from "../../workspace/ui/panes/pane-header-frame"
import { IconButton } from "../../ui/icon-button"
import { SlottedPage, type PageSlotAt } from "../../browser/page-slot"
import { agentForProvider } from "../../model/composer-options"
import { agentChoice } from "../../../onboarding/model/onboarding"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { dragToZone, type ParkDrag, useParkDrag } from "./parked-drag"
import {
  closeKeys,
  keysFor,
  pageKeys,
  type TabCommand,
  type TabSurface,
} from "./tab-keys"

const projectArtifacts = lazySurface("Artifacts", loadProjectArtifacts)

function surfaceOf(page: HTMLElement | null): TabSurface {
  return page?.closest("[data-surface]")?.getAttribute("data-surface") === "browser"
    ? "browser"
    : "window"
}
import { terminalAgentOf } from "../../workspace/model/terminal"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { noCard, shownTab, stepCard, tabCard } from "../model/tab-card"
import {
  stepTabPages,
  type TabPage,
  type TabPageEvent,
  type TabPages,
} from "../model/tab-pages"
import { loadProjectArtifacts } from "../../library"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import { isGeneral } from "../model/general-tabs"
import { AddButton } from "./general-tabs"
import { BrowserTabAsks } from "../../workspace/ui/transcript/browser-approval"
import "./project-page.css"

type WithIssues = { issues: IssuesState }
type HeldRoot = Parameters<typeof selectHeldPages>[0]

function useIssuesSelector<T>(select: (state: WithIssues) => T): T {
  return useWorkspaceSelector((state) => select(state as unknown as WithIssues))
}

function isStripless(project: string, tabs: number, parked: number): boolean {
  return tabs <= (isGeneral(project) ? 1 : 0) && parked === 0
}

export function useStripShown(project: string | null): boolean {
  return useIssuesSelector((root) => {
    if (project === null) return false
    const { tabs } = selectProjectTabs(root, project)
    const drawn = stripTabs(tabs, selectHeldPages(root as unknown as HeldRoot)).length
    const parked = root.issues.places.parking.parked.filter(
      (each) => each.project === project,
    ).length
    return !isStripless(project, drawn, parked)
  })
}

export function ProjectPage({ project, panes }: { project: string; panes: ReactNode }) {
  const general = isGeneral(project)
  useFollowProject(general ? null : project)
  const state = useIssuesSelector((root) => selectProjectTabs(root, project))
  const allParked = useIssuesSelector((root) => root.issues.places.parking)
  const parking = useMemo(() => parkingIn(allParked, project), [allParked, project])
  const parked = frontParked(parking)
  const dispatch = useDispatch()
  const shownId = shownFront(state, general)?.id ?? leadTab
  const front = parked ? parked.tab : shownFront(state, general)
  const held = useIssuesSelector((root) => selectHeldPages(root as unknown as HeldRoot))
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
  const stripless = isStripless(project, strip.length, parking.parked.length)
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
      if (command === "newTab") dispatch(issuesActions.newTabAdded({ project }))
      else if (command === "parkTab") {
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
        if (frontPage !== null && split !== null && panesOf(split).length > 1) {
          workspaceDispatch(closePane())
          return
        }
        if (shown.tab === null) return false
        const before = document.activeElement
        const held = before !== null && before !== document.body
        if (shown.parked) dispatch(issuesActions.parkedClosed({ key: shown.parked.key }))
        else workspaceDispatch(closeTab(project, shown.tab.id))
        requestAnimationFrame(() => {
          const focused = document.activeElement
          if (!held || (focused && focused !== document.body && focused.isConnected))
            return
          root.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus()
        })
      } else {
        const shown = shownTabOf((now as unknown as WithIssues).issues.places)
        const at = shown?.project === project ? (frontPage ?? shown.tab?.id) : null
        if (at) addresses.current.get(at)?.focusAddress()
      }
    },
    { over: true },
  )
  return (
    <div
      ref={page}
      className="project-page"
      data-project={project}
      data-front={front?.kind ?? "lead"}
      data-parked-front={parked ? "" : undefined}
      data-stripless={stripless ? "" : undefined}
    >
      {stripless ? null : (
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
        />
      )}
      <div
        className="project-tab-body nessa-inset-panel"
        role="tabpanel"
        id={panelId(project)}
        aria-labelledby={parked ? undefined : tabId(project, shownId)}
        aria-label={parked ? "Parked" : undefined}
      >
        {front === null && general ? (
          <GeneralStart onNew={() => dispatch(issuesActions.newTabAdded({ project }))} />
        ) : holdsPanes(front) ? (
          <div className="project-chat">{panes}</div>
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
        ) : front.kind === "artifacts" ? (
          <SurfaceBoundary place="inline">
            <Suspense fallback={null}>
              <projectArtifacts.Surface project={bodyProject} />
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
        ) : front.kind === "history" ? (
          <ProjectHistory
            onOpen={(url) => dispatch(issuesActions.browserOpened({ project, url }))}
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

type BrowserTabProps = {
  project: string
  tab: BrowserTabEntry
  parkedKey?: string
  ownTab: boolean
  onFavicon: (tab: string, icon: string | null | undefined) => void
  onPage: (event: TabPageEvent) => void
  controlRef: (controls: BrowserControls | null) => void
}

function BrowserTab(props: BrowserTabProps) {
  return (
    <SlottedPage pageId={props.tab.id}>
      {(at) => <BrowserTabPage {...props} at={at} />}
    </SlottedPage>
  )
}

function BrowserTabPage({
  project,
  tab,
  parkedKey,
  ownTab,
  at,
  onFavicon,
  onPage,
  controlRef,
}: BrowserTabProps & { at: PageSlotAt | null }) {
  const active = at !== null
  const split = at?.multi ? at : null
  const dispatch = useDispatch()
  const workspaceDispatch = useWorkspaceDispatch()
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const source = useCloudBrowserSource(tab.origin ?? lead ?? null)
  const moved = useCallback(
    (location: BrowserLocation | null) => {
      if (!location?.url) {
        onFavicon(parkedKey ?? tab.id, undefined)
        if (location && location.url === "")
          dispatch(
            parkedKey
              ? issuesActions.parkedRetitled({ key: parkedKey, url: "", title: null })
              : issuesActions.browserMoved({
                  project,
                  tab: tab.id,
                  url: "",
                  title: null,
                }),
          )
        return
      }
      const id = parkedKey ?? tab.id
      onFavicon(id, location.parked ? undefined : location.favicon)
      onPage({
        kind: "moved",
        tab: id,
        url: location.url,
        audible: location.audible === true,
      })
      const title = location.title || hostOf(location.url)
      dispatch(
        parkedKey
          ? issuesActions.parkedRetitled({ key: parkedKey, url: location.url, title })
          : issuesActions.browserMoved({
              project,
              tab: tab.id,
              url: location.url,
              title,
            }),
      )
    },
    [dispatch, onFavicon, onPage, parkedKey, project, tab.id],
  )
  const gone = useCallback(() => onPage({ kind: "gone", tab: tab.id }), [onPage, tab.id])
  const pictured = useCallback(
    (picture: BrowserPicture) => onPage({ kind: "pictured", tab: tab.id, picture }),
    [onPage, tab.id],
  )
  useLayoutEffect(
    () => () => {
      onFavicon(tab.id, undefined)
      onPage({ kind: "gone", tab: tab.id })
    },
    [onFavicon, onPage, tab.id],
  )
  const ask = (query: string) => void workspaceDispatch(askInNewChat(project, query))
  const pane = split
    ? {
        bar: headerBar({ pane: split.pane, multi: true }).bar,
        trailing: (
          <span className="workspace-browser-pane-actions">
            {ownTab ? null : (
              <IconButton
                icon="maximize"
                label="Open as a tab"
                className="workspace-browser-kept"
                draggable={false}
                onClick={() => workspaceDispatch(selectTab(project, tab.id))}
              />
            )}
            <ClosePaneButton pane={split.pane} className="workspace-browser-kept" />
          </span>
        ),
      }
    : {}
  if (projectMockOn && !hasNativeHost())
    return (
      <SampleBrowser
        className="project-browser"
        active={active}
        initialUrl={tab.url}
        initialTitle={tab.title ?? null}
        controlRef={controlRef}
        onLocationChange={moved}
        onAsk={ask}
        {...pane}
      />
    )
  return (
    <BrowserView
      className="project-browser"
      active={active}
      forwardSource={source}
      initialUrl={tab.url}
      onLocationChange={moved}
      onPicture={pictured}
      onPageGone={gone}
      controlRef={controlRef}
      tabId={tab.id}
      privateTab={tab.private === true}
      pageAsk={tab.private === true ? null : <BrowserTabAsks tabId={tab.id} />}
      onOpenTab={(url, priv) =>
        dispatch(
          issuesActions.browserOpened({
            project,
            url,
            private: priv === true,
            origin: tab.origin,
          }),
        )
      }
      onOpenPreview={(url, priv) =>
        workspaceDispatch(
          previewLink({ url, private: priv, sessionId: tab.origin ?? lead ?? null }),
        )
      }
      onPagePress={() => {
        if (!split) return
        workspaceDispatch(focusPane({ pane: split.pane }))
        const caret = document.activeElement
        if (caret instanceof HTMLElement && !split.element.contains(caret)) caret.blur()
      }}
      onPrivateChange={(priv) => {
        const url = priv ? tab.url : ""
        const title = priv ? (tab.title ?? null) : null
        if (parkedKey) {
          dispatch(
            issuesActions.parkedRetitled({ key: parkedKey, url, title, private: priv }),
          )
          return
        }
        dispatch(issuesActions.browserPrivacy({ project, tab: tab.id, private: priv }))
        if (!priv)
          dispatch(issuesActions.browserMoved({ project, tab: tab.id, url, title }))
      }}
      onOpenHistory={() => dispatch(issuesActions.historyOpened({ project }))}
      onAsk={ask}
      {...pane}
      aria-label={tab.title ?? "Browser"}
    />
  )
}

function tabId(project: string, tab: string): string {
  return `project-tab-${project}-${tab}`
}

function panelId(project: string): string {
  return `project-panel-${project}`
}

function hostOf(url: string): string | null {
  if (!URL.canParse(url)) return null
  const at = new URL(url)
  return at.host || null
}

function TabStrip({
  project,
  tabs,
  all,
  held: heldPages,
  front,
  parking,
  favicons,
  pages,
  pageDrawn,
  prepareFront,
  closeChord,
}: {
  project: string
  tabs: readonly ProjectTab[]
  all: readonly ProjectTab[]
  held: HeldPages
  front: string
  parking: Parking
  favicons: ReadonlyMap<string, string | null>
  pages: TabPages
  pageDrawn: boolean
  prepareFront: () => void
  closeChord: string
}) {
  const dispatch = useWorkspaceDispatch()
  const name = useWorkspaceSelector(
    (root) => root.workspace.channels.find((each) => each.id === project)?.name ?? "",
  )
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const leadWorking = useWorkspaceSelector((root) =>
    lead && Object.hasOwn(root.workspace.sessions, lead)
      ? root.workspace.sessions[lead]?.status === "running"
      : false,
  )
  const choose = (tab: string) => dispatch(selectTab(project, tab))
  const list = useRef<HTMLDivElement>(null)
  const strip = useRef<HTMLDivElement>(null)
  const [held, setHeld] = useState<number | null>(null)
  if (tabs.length <= 1 && held !== null) setHeld(null)
  const width = useTabWidth(strip, tabs.length + 1, held)
  const [mounted] = useState(() => new Set(tabs.map((tab) => tab.id)))
  const [card, step] = useReducer(stepCard, noCard)
  useEffect(() => step({ kind: "select" }), [front])
  const open = new Set(tabs.map((tab) => tab.id))
  for (const tab of card.kind === "idle" ? [] : [card.tab])
    if (!open.has(tab)) step({ kind: "gone", tab })
  useEffect(() => {
    if (card.kind === "wait") {
      const tab = card.tab
      const timer = setTimeout(() => step({ kind: "elapse", tab }), tabCard.delayMs)
      return () => clearTimeout(timer)
    }
    if (card.kind === "idle" && card.warm) {
      const timer = setTimeout(() => step({ kind: "cool" }), tabCard.warmMs)
      return () => clearTimeout(timer)
    }
  }, [card])
  const hover = (tab: string) => {
    if (card.kind === "idle" && pageDrawn) prepareFront()
    step({ kind: "enter", tab, front })
  }
  const carded = shownTab(card, front, open)
  const [instant, setInstant] = useState(false)
  const shownBefore = useRef<string | null>(null)
  if (shownBefore.current !== carded) {
    if (carded) setInstant(shownBefore.current !== null || card.warm)
    shownBefore.current = carded
  }
  const shut = (tab: string) => {
    const held = list.current?.contains(document.activeElement) ?? false
    setHeld(
      heldAfterClose({
        drawn: width,
        count: tabs.length + 1,
        last: tabs.at(-1)?.id === tab,
      }),
    )
    dispatch(closeTab(project, tab))
    if (held)
      requestAnimationFrame(() =>
        list.current
          ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
          ?.focus(),
      )
  }
  return (
    <ProjectTabList
      strip={strip}
      list={list}
      name={name}
      ids={
        isGeneral(project)
          ? tabs.map((tab) => tab.id)
          : tabs.length > 0
            ? [leadTab, ...tabs.map((tab) => tab.id)]
            : []
      }
      front={front}
      width={width}
      onChoose={choose}
      after={
        <>
          <span className="project-tabs-space" data-tauri-drag-region data-park-zone="" />
          <ParkedDock project={project} parking={parking} favicons={favicons} />
          {parking.parked.length > 0 ? (
            <span className="project-tabs-rule" aria-hidden />
          ) : null}
          <AddButton
            shortcut={shortcutOf(pageKeys, "newTab")}
            onAdd={() => dispatch(issuesActions.newTabAdded({ project }))}
          />
          {carded ? (
            <BrowserTabCard
              project={project}
              tab={tabs.find((tab) => tab.id === carded)}
              favicon={favicons.get(carded)}
              page={pages.get(carded)}
              strip={strip}
              instant={instant}
            />
          ) : null}
        </>
      }
    >
      {tabs.length > 0 && !isGeneral(project) ? (
        <TabButton
          project={project}
          holdsPanes
          id={leadTab}
          selected={front === leadTab}
          label={name}
          icon={<ProjectFace project={project} working={leadWorking} />}
          onSelect={choose}
        />
      ) : null}
      {tabs.map((tab) => (
        <ProjectTabButton
          key={tab.id}
          project={project}
          tab={tab}
          favicon={favicons.get(tab.id)}
          fresh={tab.kind === "new" && !mounted.has(tab.id)}
          selected={tab.id === front}
          audible={pages.get(tab.id)?.audible === true}
          described={carded === tab.id}
          onSelect={choose}
          onClose={shut}
          onPark={(id) => dispatch(issuesActions.tabParked({ project, tab: id }))}
          onSpinOff={(id) => dispatch(spinOffTab(project, id))}
          onReorder={(id, x, y) => {
            const index = reorderIndex(id, x, y)
            if (index === null) return false
            dispatch(
              issuesActions.tabMoved({
                project,
                tab: id,
                index: fullIndex(all, heldPages, id, index),
              }),
            )
            return true
          }}
          closeChord={closeChord}
          onHover={tab.kind === "browser" ? hover : undefined}
          onUnhover={tab.kind === "browser" ? () => step({ kind: "leave" }) : undefined}
        />
      ))}
    </ProjectTabList>
  )
}

export function useTabWidth(
  strip: RefObject<HTMLDivElement | null>,
  count: number,
  held: number | null = null,
): number {
  return shownWidth(fitWidth(useRoom(strip), count), held)
}

export function ProjectTabList({
  strip,
  list,
  name,
  ids,
  front,
  width,
  onChoose,
  before,
  after,
  children,
}: {
  strip: RefObject<HTMLDivElement | null>
  list: RefObject<HTMLDivElement | null>
  name: string
  ids: readonly string[]
  front: string
  width: number
  onChoose: (tab: string) => void
  before?: ReactNode
  after?: ReactNode
  children: ReactNode
}) {
  useLayoutEffect(() => {
    list.current
      ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest", inline: "nearest" })
  }, [list, front, ids.length])
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (
      !(event.target instanceof HTMLElement) ||
      event.target.getAttribute("role") !== "tab"
    )
      return
    const at = ids.indexOf(front)
    const next =
      event.key === "ArrowRight"
        ? ids[(at + 1) % ids.length]
        : event.key === "ArrowLeft"
          ? ids[(at + ids.length - 1) % ids.length]
          : event.key === "Home"
            ? ids[0]
            : event.key === "End"
              ? ids[ids.length - 1]
              : undefined
    if (next === undefined) return
    event.preventDefault()
    const tabs = event.currentTarget
    onChoose(next)
    requestAnimationFrame(() =>
      tabs.querySelector<HTMLElement>(`[data-tab="${CSS.escape(next)}"]`)?.focus(),
    )
  }
  return (
    <div ref={strip} className="project-tabs">
      {before}
      <div
        ref={list}
        className="project-tabs-list"
        style={{ "--project-tab-width": `${width}px` } as CSSProperties}
        role="tablist"
        aria-label={name}
        onKeyDown={onKeyDown}
      >
        {children}
      </div>
      {after}
    </div>
  )
}

function reserved(child: HTMLElement): number {
  if (child.classList.contains("project-tabs-space"))
    return parseFloat(getComputedStyle(child).minWidth) || 0
  return child.offsetWidth
}

function useRoom(strip: RefObject<HTMLDivElement | null>): number {
  const [room, setRoom] = useState<number>(tabWidth.widest * 4)
  useLayoutEffect(() => {
    const node = strip.current
    if (!node) return
    const measure = () => {
      const style = getComputedStyle(node)
      const taken = [...node.children]
        .filter((child) => !child.classList.contains("project-tabs-list"))
        .reduce((sum, child) => sum + reserved(child as HTMLElement), 0)
      setRoom(
        node.clientWidth -
          parseFloat(style.paddingLeft) -
          parseFloat(style.paddingRight) -
          taken -
          parseFloat(style.columnGap || "0") * 2 -
          tabWidth.spare,
      )
    }
    measure()
    const watch = new ResizeObserver(measure)
    watch.observe(node)
    return () => watch.disconnect()
  }, [strip])
  return room
}

function ProjectTabButton({
  project,
  tab,
  favicon,
  fresh,
  selected,
  audible,
  described,
  onSelect,
  onClose,
  onPark,
  onSpinOff,
  onReorder,
  closeChord,
  onHover,
  onUnhover,
}: {
  project: string
  tab: ProjectTab
  onPark?: (id: string) => void
  onSpinOff: (id: string) => void
  onReorder?: (id: string, x: number, y: number) => boolean
  favicon: string | null | undefined
  fresh: boolean
  selected: boolean
  audible: boolean
  described: boolean
  onSelect: (id: string) => void
  onClose: (id: string) => void
  closeChord: string
  onHover?: (id: string) => void
  onUnhover?: () => void
}) {
  const label = useTabLabel(project, tab, favicon)
  const agent = useSyncExternalStore(
    subscribeAgentTabs,
    () => tab.kind === "browser" && agentTabActive(tab.id),
    () => false,
  )
  return (
    <TabButton
      project={project}
      holdsPanes
      id={tab.id}
      selected={selected}
      fresh={fresh}
      label={label.text}
      icon={label.icon}
      agent={agent}
      privateTab={tab.kind === "browser" && tab.private === true}
      audible={audible}
      described={described}
      dragItem={tab.kind === "browser" ? paneItemKey(pageItem(tab.id)) : undefined}
      onSelect={onSelect}
      onClose={onClose}
      onDragStart={
        onPark && tab.kind !== "new"
          ? (event) =>
              dragToZone(event, {
                kind: "tab",
                label: label.text,
                zone: "[data-park-zone]",
                landOn: ".project-park",
                onDrop: () => onPark(tab.id),
                onMove: (x, y) => onReorder?.(tab.id, x, y) ?? false,
                elsewhere: portable(tab)
                  ? {
                      zone: "[data-recents-zone]",
                      onDrop: () => onSpinOff(tab.id),
                    }
                  : undefined,
              })
          : undefined
      }
      closeChord={selected ? closeChord : undefined}
      onHover={onHover}
      onUnhover={onUnhover}
    />
  )
}

function reorderIndex(id: string, x: number, y: number): number | null {
  const list = document.querySelector<HTMLElement>(".project-tabs-list")
  if (!list) return null
  const band = list.getBoundingClientRect()
  if (y < band.top - 14 || y > band.bottom + 14) return null
  const others = [...list.querySelectorAll<HTMLElement>("[data-tab]")].filter(
    (node) => node.dataset.tab !== leadTab && node.dataset.tab !== id,
  )
  const before = others.filter((node) => {
    const rect = node.getBoundingClientRect()
    return x > rect.left + rect.width / 2
  })
  return before.length
}

function cardId(project: string, tab: string): string {
  return `${tabId(project, tab)}-card`
}

function BrowserTabCard({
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

export function placeTabLabel(kind: "tasks" | "chats" | "artifacts"): {
  text: string
  icon: ReactNode
} {
  if (kind === "artifacts")
    return { text: "Artifacts", icon: <DesktopIcon name="library" /> }
  return kind === "tasks"
    ? { text: "Tasks", icon: <PlaceGlyph name="issues" /> }
    : { text: "Chats", icon: <DesktopIcon name="search" /> }
}

export function useTabLabel(
  project: string,
  tab: ProjectTab,
  favicon: string | null | undefined,
): { text: string; icon: ReactNode } {
  const copy = useIssuesSelector((root) => selectProjectCopy(root, project))
  const session = useWorkspaceSelector((root) =>
    tab.kind === "chat" && Object.hasOwn(root.workspace.sessions, tab.sessionId)
      ? root.workspace.sessions[tab.sessionId]
      : undefined,
  )
  const terminal = useWorkspaceSelector((root) =>
    tab.kind === "terminal" && Object.hasOwn(root.workspace.terminals, tab.terminalId)
      ? root.workspace.terminals[tab.terminalId]
      : undefined,
  )
  if (tab.kind === "tasks" || tab.kind === "chats" || tab.kind === "artifacts")
    return placeTabLabel(tab.kind)
  if (tab.kind === "new")
    return { text: "New tab", icon: <AppFace face={{ kind: "newTab" }} size={16} /> }
  if (tab.kind === "history")
    return { text: "History", icon: <DesktopIcon name="history" /> }
  if (tab.kind === "task") {
    const card: IssueCard | undefined = Object.hasOwn(copy.held, tab.issueId)
      ? copy.held[tab.issueId]
      : undefined
    return {
      text: card ? card.title : "Task",
      icon: <StatusRing status={card ? shownStatus(copy, card) : "todo"} />,
    }
  }
  if (tab.kind === "chat") {
    const text = session?.title.trim() ? session.title : "New chat"
    return {
      text,
      icon: (
        <AppFace
          face={
            session
              ? {
                  kind: "agent",
                  agent: (labAgents.find(([t]) => session.title.includes(t))?.[1] ??
                    agentOf(session.model)) as never,
                }
              : { kind: "draft" }
          }
          size={16}
        />
      ),
    }
  }
  if (tab.kind === "terminal") {
    const text = withoutPath(terminal?.title ?? "") || "Terminal"
    const agent = terminalAgentOf(terminal)
    return {
      text,
      icon: (
        <AppFace
          face={agent ? { kind: "agent", agent } : { kind: "terminal" }}
          size={16}
        />
      ),
    }
  }
  const icon =
    favicon !== undefined
      ? favicon
      : URL.canParse(tab.url)
        ? browserFavicons.peek(tab.url)
        : null
  return {
    text: tab.title ?? (tab.url ? (hostOf(tab.url) ?? tab.url) : "Browser"),
    icon: icon ? (
      <img alt="" className="browser-tab-favicon" src={icon} draggable={false} />
    ) : (
      <DesktopIcon name="site" />
    ),
  }
}

function useTabLayout(project: string, id: string, holds: boolean): PaneLayout | null {
  return useWorkspaceSelector((root) => {
    if (!holds) return null
    const places = (root as unknown as WithIssues).issues.places
    const key = `${project}/${id}`
    if (shownTabOf(places)?.key === key) return root.workspace.panes
    const held = root.workspace.tabLayouts
    return Object.hasOwn(held, key) ? (held[key] ?? null) : null
  })
}

function faceOf(
  root: WithIssues & { workspace: WorkspaceState },
  item: string,
): FaceKind {
  const parsed = paneItemOf(item)
  const workspace = root.workspace
  if (parsed?.kind === "terminal") {
    const terminal = Object.hasOwn(workspace.terminals, parsed.terminalId)
      ? workspace.terminals[parsed.terminalId]
      : undefined
    const agent = terminalAgentOf(terminal)
    return agent ? { kind: "agent", agent } : { kind: "terminal" }
  }
  if (parsed?.kind === "app") return { kind: "app", name: appName(parsed.app.appId) }
  if (parsed?.kind === "page") {
    const url = pageTabOf(root.issues.places, parsed.pageId)?.url ?? ""
    return { kind: "site", icon: URL.canParse(url) ? browserFavicons.peek(url) : null }
  }
  if (parsed?.kind !== "session") return { kind: "draft" }
  const session = Object.hasOwn(workspace.sessions, parsed.sessionId)
    ? workspace.sessions[parsed.sessionId]
    : undefined
  if (!session) return { kind: "draft" }
  if (leadOf(workspace, session.channelId) === parsed.sessionId)
    return projectFaceOf(workspace, session.channelId)
  return { kind: "agent", agent: agentOf(session.model) }
}

function projectFaceOf(workspace: WorkspaceState, project: string): FaceKind {
  return projectFace(
    project,
    workspace.channels.find((each) => each.id === project)?.name ?? project,
  )
}

function withoutPath(title: string): string {
  return title
    .split(/\s+/)
    .filter((word) => !/^(~|\/|\.{1,2}\/)/.test(word) && !word.includes("/"))
    .join(" ")
    .trim()
}

function usePaneFaces(items: readonly string[]): FaceKind[] {
  const joined = useIssuesSelector((root) =>
    items
      .map((item) =>
        JSON.stringify(faceOf(root as WithIssues & { workspace: WorkspaceState }, item)),
      )
      .join("\n"),
  )
  return useMemo(
    () =>
      joined === "" ? [] : joined.split("\n").map((each) => JSON.parse(each) as FaceKind),
    [joined],
  )
}

function PaneStack({ layout }: { layout: PaneLayout }) {
  const all = panesOf(layout)
  const focused = all.find((pane) => pane.key === layout.focused) ?? all[0]
  const shown = [focused, ...all.filter((pane) => pane !== focused)].slice(0, 3)
  const faces = usePaneFaces(shown.map((pane) => pane.item))
  const seen = new Map<string, number>()
  const cards = faces.map((face, depth) => {
    const kind = faceKey(face)
    const nth = seen.get(kind) ?? 0
    seen.set(kind, nth + 1)
    return { key: `${kind}#${nth}`, face, depth }
  })
  const ordered = [...cards].sort((x, y) => (x.key < y.key ? -1 : x.key > y.key ? 1 : 0))
  return (
    <span className="project-tab-stack">
      {ordered.map((card) => (
        <span key={card.key} className="project-tab-stack-face" data-depth={card.depth}>
          <AppFace face={card.face} size={16} />
        </span>
      ))}
    </span>
  )
}

function ProjectFace({
  project,
  size = 16,
  working = false,
}: {
  project: string
  size?: number
  working?: boolean
}) {
  const name = useWorkspaceSelector(
    (root) =>
      root.workspace.channels.find((each) => each.id === project)?.name ?? project,
  )
  return <AppFace face={projectFace(project, name)} size={size} working={working} />
}

function PaneFace({ item, size = 16 }: { item: string; size?: number }) {
  const [face] = usePaneFaces([item])
  return face ? <AppFace face={face} size={size} /> : null
}

function caretAt(at: DOMRect, left: number): React.CSSProperties {
  return {
    top: at.bottom + 10,
    left,
    ["--caret-x" as string]: `${at.left + at.width / 2 - left}px`,
  }
}

const statusWords = {
  running: "Working",
  "needs-you": "Needs you",
  idle: "Idle",
} as const

function TabPanesMenu({
  title,
  layout,
  at,
  selected,
  onSelectTab,
  onDone,
}: {
  title: string
  layout: PaneLayout
  at: DOMRect
  selected: boolean
  onSelectTab: () => void
  onDone: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const [query, setQuery] = useState("")
  const views = usePaneViews()
  const rows = useWorkspaceSelector(
    (root) =>
      panesOf(layout).map((pane) => {
        const item = paneItemOf(pane.item)
        const workspace = root.workspace
        if (item?.kind === "session") {
          const session = Object.hasOwn(workspace.sessions, item.sessionId)
            ? workspace.sessions[item.sessionId]
            : undefined
          const agent = session ? agentForProvider(session.model.provider) : undefined
          const agentName = agent ? (agentChoice(agent)?.name ?? agent) : null
          return {
            key: pane.key,
            item: pane.item,
            title: session?.title.trim() ? session.title : "New chat",
            detail: session
              ? [agentName, statusWords[session.status]].filter(Boolean).join(" · ")
              : "Not started",
          }
        }
        if (item?.kind === "terminal") {
          const terminal = Object.hasOwn(workspace.terminals, item.terminalId)
            ? workspace.terminals[item.terminalId]
            : undefined
          return {
            key: pane.key,
            item: pane.item,
            title: withoutPath(terminal?.title ?? "") || "Terminal",
            detail: "Terminal",
          }
        }
        if (item?.kind === "app")
          return {
            key: pane.key,
            item: pane.item,
            title: viewTitle(views, item.app),
            detail: "App",
          }
        const places = (root as unknown as WithIssues).issues.places
        const page = item?.kind === "page" ? pageTabOf(places, item.pageId) : null
        const host = page ? hostOf(page.url) : null
        return {
          key: pane.key,
          item: pane.item,
          title: page?.title ?? host ?? "Browser",
          detail: host ?? "",
        }
      }),
    shallowEqualRows,
  )
  useEffect(() => {
    const away = (event: PointerEvent) => {
      if (!(event.target as HTMLElement).closest(".project-tab-panes, .project-tab-icon"))
        onDone()
    }
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") onDone()
    }
    window.addEventListener("pointerdown", away)
    window.addEventListener("keydown", escape)
    return () => {
      window.removeEventListener("pointerdown", away)
      window.removeEventListener("keydown", escape)
    }
  }, [onDone])
  const needle = query.trim().toLowerCase()
  const shown = rows.filter(
    (row) => !needle || `${row.title} ${row.detail}`.toLowerCase().includes(needle),
  )
  return createPortal(
    <PopoverSurface
      className="project-park-menu project-tab-panes"
      data-cover="park-menu"
      role="dialog"
      aria-label={title}
      style={caretAt(at, Math.max(8, at.left - 10))}
      onPointerDown={(event) => event.stopPropagation()}
      onClick={(event) => event.stopPropagation()}
    >
      <div className="project-park-menu-head">
        <p className="project-park-menu-title">{title}</p>
      </div>
      <SearchField
        className="project-park-search"
        placeholder="Search"
        aria-label="Search this tab"
        value={query}
        autoFocus
        onValueChange={setQuery}
      />
      <div className="project-park-rows" role="list">
        {shown.map((row) => (
          <div
            key={row.key}
            className="project-park-row"
            role="listitem"
            data-selected={(selected && layout.focused === row.key) || undefined}
          >
            <button
              type="button"
              className="project-park-row-open"
              onClick={() => {
                if (!selected) onSelectTab()
                dispatch(workspaceActions.focusPane({ pane: row.key }))
                onDone()
              }}
            >
              <PaneFace item={row.item} size={22} />
              <span className="project-park-row-text">
                <span className="project-park-row-title">{row.title}</span>
                {row.detail ? (
                  <span className="project-park-row-line">{row.detail}</span>
                ) : null}
              </span>
            </button>
          </div>
        ))}
        {shown.length === 0 ? (
          <p className="project-park-empty">Nothing matches</p>
        ) : null}
      </div>
    </PopoverSurface>,
    document.body,
  )
}

function shallowEqualRows(
  a: readonly { key: number; title: string; detail: string }[],
  b: readonly { key: number; title: string; detail: string }[],
): boolean {
  return (
    a.length === b.length &&
    a.every(
      (row, i) =>
        row.key === b[i].key && row.title === b[i].title && row.detail === b[i].detail,
    )
  )
}

export function TabButton({
  project,
  id,
  selected,
  fresh = false,
  label,
  icon,
  audible = false,
  described = false,
  agent = false,
  privateTab = false,
  holdsPanes = false,
  dragItem,
  onSelect,
  onClose,
  onDragStart,
  closeChord,
  onHover,
  onUnhover,
}: {
  project: string
  onDragStart?: (event: React.PointerEvent<HTMLDivElement>) => void
  id: string
  selected: boolean
  fresh?: boolean
  label: string
  icon: ReactNode
  audible?: boolean
  described?: boolean
  agent?: boolean
  privateTab?: boolean
  holdsPanes?: boolean
  dragItem?: string
  onSelect: (id: string) => void
  onClose?: (id: string) => void
  closeChord?: string
  onHover?: (id: string) => void
  onUnhover?: () => void
}) {
  const layout = useTabLayout(project, id, holdsPanes)
  const paneCount = layout ? panesOf(layout).length : 0
  const stackIcon = useRef<HTMLButtonElement>(null)
  const [panesAt, setPanesAt] = useState<DOMRect | null>(null)
  const views = usePaneViews()
  const focusedTitle = useWorkspaceSelector((root) => {
    if (!layout || paneCount < 2) return null
    const pane = panesOf(layout).find((each) => each.key === layout.focused)
    const item = pane ? paneItemOf(pane.item) : null
    if (item?.kind === "terminal") return "Terminal"
    if (item?.kind === "app") return viewTitle(views, item.app)
    if (item?.kind === "page") {
      const page = pageTabOf((root as unknown as WithIssues).issues.places, item.pageId)
      return page ? (page.title ?? hostOf(page.url) ?? "Browser") : null
    }
    if (item?.kind !== "session") return null
    return Object.hasOwn(root.workspace.sessions, item.sessionId)
      ? (root.workspace.sessions[item.sessionId]?.title ?? null)
      : "New chat"
  })
  const shownLabel = focusedTitle ?? label
  return (
    <div
      role="tab"
      id={tabId(project, id)}
      tabIndex={selected ? 0 : -1}
      aria-selected={selected}
      aria-controls={selected ? panelId(project) : undefined}
      aria-keyshortcuts={
        [onClose ? "Delete" : "", paneCount > 1 ? "ArrowDown" : ""]
          .filter(Boolean)
          .join(" ") || undefined
      }
      className="project-tab"
      data-tab={id}
      data-drag-item={dragItem}
      data-fresh={fresh || undefined}
      data-audible={audible || undefined}
      data-agent={agent ? "active" : undefined}
      data-private={privateTab || undefined}
      title={onHover ? undefined : shownLabel}
      aria-describedby={described ? cardId(project, id) : undefined}
      onPointerEnter={onHover ? () => onHover(id) : undefined}
      onPointerLeave={onUnhover}
      onPointerDown={onDragStart}
      onClick={() => onSelect(id)}
      onAuxClick={(event) => {
        if (event.button === 1 && onClose) onClose(id)
      }}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault()
          onSelect(id)
        } else if ((event.key === "Delete" || event.key === "Backspace") && onClose) {
          event.preventDefault()
          onClose(id)
        } else if (event.key === "ArrowDown" && paneCount > 1) {
          event.preventDefault()
          setPanesAt(stackIcon.current?.getBoundingClientRect() ?? null)
        }
      }}
    >
      {paneCount > 1 ? (
        <button
          ref={stackIcon}
          type="button"
          className="project-tab-icon"
          data-stacked={Math.min(paneCount, 3)}
          aria-label={`${paneCount} side by side`}
          aria-haspopup="dialog"
          aria-expanded={panesAt !== null}
          tabIndex={selected ? 0 : -1}
          {...tooltip(`${paneCount} side by side`)}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={(event) => {
            event.stopPropagation()
            setPanesAt(
              panesAt ? null : (stackIcon.current?.getBoundingClientRect() ?? null),
            )
          }}
        >
          {layout ? <PaneStack layout={layout} /> : icon}
        </button>
      ) : (
        <span className="project-tab-icon">{icon}</span>
      )}
      {panesAt && layout ? (
        <TabPanesMenu
          title="In this tab"
          layout={layout}
          at={panesAt}
          selected={selected}
          onSelectTab={() => onSelect(id)}
          onDone={() => setPanesAt(null)}
        />
      ) : null}
      <span className="project-tab-label">{shownLabel}</span>
      {audible ? (
        <DesktopIcon
          name="speaker"
          className="project-tab-sound"
          aria-label="Playing sound"
        />
      ) : null}
      {onClose ? (
        <button
          type="button"
          className="project-tab-close"
          aria-label={`Close ${label}`}
          {...(closeChord ? tooltip("Close tab", { shortcut: closeChord }) : {})}
          tabIndex={-1}
          onClick={(event) => {
            event.stopPropagation()
            onClose(id)
          }}
        >
          <DesktopIcon name="close" size={11} />
        </button>
      ) : null}
    </div>
  )
}

const dockFaces = 3

function faceGroups(parked: readonly ParkedTab[]) {
  const groups = new Map<string, { each: ParkedTab; keys: string[]; size: number }>()
  for (const each of [...parked].reverse()) {
    const id =
      each.tab.kind === "browser"
        ? `web:${hostOf(each.tab.url) ?? each.tab.url}`
        : each.key
    const group = groups.get(id)
    if (group)
      groups.set(id, { ...group, keys: [...group.keys, each.key], size: group.size + 1 })
    else groups.set(id, { each, keys: [each.key], size: 1 })
  }
  return [...groups.values()]
}

function ParkedDock({
  project,
  parking,
  favicons,
}: {
  project: string
  parking: Parking
  favicons: ReadonlyMap<string, string | null>
}) {
  const drag = useParkDrag()
  const [listOpen, setListOpen] = useState(false)
  const ordered = [...parking.parked].reverse()
  const [query, setQuery] = useState("")
  const pill = useRef<HTMLButtonElement>(null)
  const at = listOpen ? pill.current?.getBoundingClientRect() : undefined
  const parkingTab = drag.kind === "tab" || drag.kind === "landing"
  const count = parking.parked.length
  const shownParked = frontParked(parking)
  const faces = faceGroups(
    parking.parked.filter((each) => each.key !== shownParked?.key),
  ).slice(0, dockFaces)
  if (count === 0 && listOpen) setListOpen(false)
  useEffect(() => {
    if (!listOpen) {
      setQuery("")
      return
    }
    const away = (event: PointerEvent) => {
      if (!(event.target as HTMLElement).closest(".project-park")) setListOpen(false)
    }
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") setListOpen(false)
    }
    window.addEventListener("pointerdown", away)
    window.addEventListener("keydown", escape)
    return () => {
      window.removeEventListener("pointerdown", away)
      window.removeEventListener("keydown", escape)
    }
  }, [listOpen])
  return (
    <div
      className="project-park"
      data-park-zone=""
      data-over={(drag.kind === "tab" && drag.over) || undefined}
      data-landing={drag.kind === "landing" || undefined}
      data-dragging={parkingTab || undefined}
      aria-label="Parked"
    >
      {count > 0 && !parkingTab ? (
        <button
          ref={pill}
          type="button"
          className="project-park-pill"
          aria-haspopup="dialog"
          aria-expanded={listOpen}
          aria-label={`${count} parked`}
          data-selected={parking.front !== null || undefined}
          onClick={() => setListOpen(!listOpen)}
        >
          {shownParked ? (
            <ParkedFace
              each={shownParked}
              favicon={favicons.get(shownParked.key)}
              selected
            />
          ) : null}
          {shownParked ? (
            <ParkedFrontLabel
              each={shownParked}
              favicon={favicons.get(shownParked.key)}
            />
          ) : null}
          <span className="project-park-faces" data-tucked={shownParked ? "" : undefined}>
            {faces.map(({ each }) => (
              <ParkedFace
                key={each.key}
                each={each}
                favicon={favicons.get(each.key)}
                selected={false}
              />
            ))}
          </span>
          <span className="project-park-count">{count}</span>
        </button>
      ) : null}
      {listOpen && at ? (
        <PopoverSurface
          className="project-park-menu"
          data-cover="park-menu"
          role="dialog"
          aria-label="Parked"
          style={caretAt(at, Math.max(8, at.right - 300))}
        >
          <div className="project-park-menu-head">
            <p className="project-park-menu-title">Parked</p>
          </div>
          {count > dockFaces ? (
            <SearchField
              className="project-park-search"
              placeholder="Search"
              aria-label="Search parked"
              value={query}
              autoFocus
              onValueChange={setQuery}
            />
          ) : null}
          <div className="project-park-rows" role="list">
            {ordered.map((each) => (
              <ParkedRow
                key={each.key}
                last={each.key === ordered[0]?.key && parking.front !== each.key}
                project={project}
                each={each}
                query={query}
                selected={parking.front === each.key}
                favicon={favicons.get(each.key)}
                onPicked={() => setListOpen(false)}
              />
            ))}
          </div>
        </PopoverSurface>
      ) : null}
      {parkingTab ? (
        <span className="project-park-hint">
          <DesktopIcon name="add" size={12} />
          Park
        </span>
      ) : null}
      {drag.kind !== "idle" && !(drag.kind === "tab" && (drag.reordering || drag.carded))
        ? createPortal(
            <div
              className="project-park-ghost"
              data-landing={drag.kind === "landing" || undefined}
              style={ghostStyle(drag)}
            >
              {drag.label}
            </div>,
            document.body,
          )
        : null}
    </div>
  )
}

const ghostHalf = 104

function ghostStyle(drag: Exclude<ParkDrag, { kind: "idle" }>): CSSProperties {
  const x = Math.min(Math.max(drag.x, ghostHalf + 8), window.innerWidth - ghostHalf - 8)
  const y = Math.max(drag.y + 22, 24)
  if (drag.kind !== "landing") return { left: x, top: y }
  return {
    left: x,
    top: y,
    "--land-x": `${drag.toX - x}px`,
    "--land-y": `${drag.toY - y}px`,
  } as CSSProperties
}

function useParkedFacts(each: ParkedTab, favicon: string | null | undefined) {
  const label = useTabLabel(each.project, each.tab, favicon)
  const working = useWorkspaceSelector((root) =>
    each.tab.kind === "chat" && Object.hasOwn(root.workspace.sessions, each.tab.sessionId)
      ? root.workspace.sessions[each.tab.sessionId]?.status === "running"
      : false,
  )
  const projectName = useWorkspaceSelector(
    (root) => root.workspace.channels.find((c) => c.id === each.project)?.name ?? "",
  )
  const detail =
    each.tab.kind === "browser"
      ? (hostOf(each.tab.url) ?? each.tab.url)
      : each.tab.kind === "chat"
        ? "Chat"
        : each.tab.kind === "terminal"
          ? "Terminal"
          : label.text
  return { label, working, projectName, detail }
}

function ParkedFrontLabel({
  each,
  favicon,
}: {
  each: ParkedTab
  favicon: string | null | undefined
}) {
  const { label } = useParkedFacts(each, favicon)
  return <span className="project-park-front">{label.text}</span>
}

function ParkedFace({
  each,
  favicon,
  selected,
}: {
  each: ParkedTab
  favicon: string | null | undefined
  selected: boolean
}) {
  const { label, working } = useParkedFacts(each, favicon)
  return (
    <span
      className="project-park-face"
      data-working={working || undefined}
      data-selected={selected || undefined}
    >
      {label.icon}
    </span>
  )
}

function ParkedRow({
  project,
  each,
  last,
  query,
  selected,
  favicon,
  onPicked,
}: {
  project: string
  each: ParkedTab
  last: boolean
  query: string
  selected: boolean
  favicon: string | null | undefined
  onPicked: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const { label, working, projectName, detail } = useParkedFacts(each, favicon)
  const needle = query.trim().toLowerCase()
  if (
    needle &&
    ![label.text, detail, projectName].some((t) => t.toLowerCase().includes(needle))
  )
    return null
  return (
    <div
      className="project-park-row"
      role="listitem"
      data-selected={selected || undefined}
      onPointerDown={(event) =>
        dragToZone(event, {
          kind: "chip",
          label: label.text,
          zone: ".project-tabs-list, .project-tabs .issues-add",
          onDrop: () => {
            onPicked()
            dispatch(unparkTab(project, each.key))
          },
        })
      }
    >
      <button
        type="button"
        className="project-park-row-open"
        onClick={() => {
          dispatch(
            selected
              ? issuesActions.parkedHidden()
              : issuesActions.parkedShown({ key: each.key }),
          )
          onPicked()
        }}
      >
        <span className="project-park-tile">
          <span className="project-park-icon">{label.icon}</span>
        </span>
        <span className="project-park-row-text">
          <span className="project-park-row-title">{label.text}</span>
          <span className="project-park-row-line">
            {[last ? "Last open" : null, detail !== label.text ? detail : null]
              .filter(Boolean)
              .join(" · ")}
          </span>
        </span>
        {working ? <span className="project-park-live" aria-label="Working" /> : null}
      </button>
      <button
        type="button"
        className="project-park-move"
        aria-label={`Move ${label.text} to tabs`}
        {...tooltip("Move to tabs")}
        onClick={() => {
          onPicked()
          dispatch(unparkTab(project, each.key))
        }}
      >
        <DesktopIcon name="newTab" size={12} />
      </button>
      <button
        type="button"
        className="project-park-close"
        aria-label={`Close ${label.text}`}
        onClick={() => dispatch(issuesActions.parkedClosed({ key: each.key }))}
      >
        <DesktopIcon name="close" size={10} />
      </button>
    </div>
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
