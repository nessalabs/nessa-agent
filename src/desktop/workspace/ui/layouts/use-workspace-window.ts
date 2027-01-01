import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type RefObject,
} from "react"
import type { HostKind } from "../../../../host/features"
import { useBrowserRuntime } from "../../../browser/browser-runtime"
import { reducedMotion } from "../../../adapters/motion-preference"
import { useEdgePeek, type EdgePeekControls } from "../../../adapters/use-edge-peek"
import { useWindowWidth } from "../../../adapters/window-width"
import { usePanelPreference } from "../../../adapters/window-preferences"
import {
  clampPanel,
  PANEL_MAX_WIDTH,
  PANEL_MIN_WIDTH,
  panelWidth,
  type PanelPlace,
} from "../../../model/right-panel"
import { draggedEdge } from "../../../model/side-column"
import { defaultDesktopTheme, type DesktopThemeId } from "../../../model/theme"
import type { DesktopStore } from "../../../store"
import { workspaceDragOptions } from "../../adapters/dom/split-panes-drag"
import { useSplitPanesDrag, type SplitPanesSource } from "../../../split-panes"
import {
  focusInFront,
  performanceFocusClock,
  useFocusFollowsPane,
} from "../../adapters/dom/focus"
import { useWidgetEscape, type EscapeScopes } from "../../adapters/dom/widget-escape"
import { labelOf, useKeyBindings, type Binding } from "../../../adapters/key-bindings"
import { drawn } from "../../../model/side-column"
import {
  arrangementShown,
  panelShown,
  canOpenBeside,
  closeInFront,
  focusPane,
  newSession,
  openTerminal,
  openTerminalBeside,
  nudgePane,
  openAppView,
  openBeside,
  openChannel,
  openSession,
  resizeSessionList,
  resizeSidebar,
  selectChannel as chooseChannel,
  sendOrKeep,
  showContent,
  toggleChannel,
  toggleChatDetails,
  toggleSessionList,
  toggleSidebar,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import { desktopEventBus } from "../../../adapters/desktop-event-bus"
import { reviewWaitsIn } from "../../adapters/gateway/review-notices"
import { paneBoxFrame, usePaintedWithPanes } from "../../adapters/store/paint-with-panes"
import {
  selectWorkspaceKeysSuspended,
  selectChannel,
  selectChrome,
  selectDraft,
  selectFocusedPaneKey,
  selectInFront,
  selectPaneShape,
  selectPanelAsked,
  selectPanelSet,
  selectPanes,
  selectSession,
  selectSessionListOpen,
  selectView,
} from "../../adapters/store/selectors"
import { workspaceSplitPanes } from "../../adapters/store/split-panes-source"
import { onPageView, pageKey, type PageKeyContext } from "../../model/sidebar-view"
import { useSidebarViewState, type SidebarView } from "../chrome/sidebar-view"
import { panesOf, type Direction } from "../../../split-panes/model/pane-layout"
import { useResolveFailure } from "../../../toasts"
import { sameContent } from "../../application/workspace-state"
import type { SwitcherRow } from "../../model/session-search"
import { firstShellChannel } from "../../model/terminal"
import { columnWidth, sessionListLimits } from "../../model/window-fit"
import type { ChannelSettingsRequest } from "../channel-settings/channel-settings"
import type { SwitcherMode } from "../quick-switcher/quick-switcher"
import {
  resolveTerminalOpenFailures,
  useWindowOpenTerminal,
} from "../terminals/use-open-terminal"
import {
  type ChannelSettingsOpenOptions,
  type OpenTerminalOptions,
  type ShortcutCommand,
  type WorkspaceFrame,
} from "../workspace-frame"
import type { TrailDirection } from "../../model/window-trail"
import { keysReach, terminalTakesControl } from "../keys-in-front"
import { workspaceShortcuts } from "./shortcuts"
import { useWindowTrail, type TrailControls } from "./use-window-trail"
import { workspacePlace } from "../../adapters/store/window-places"
import type { SidebarRegion } from "./workspace-layout"
import type { LibraryOpening } from "../../../library/open-library"

function useWindowFrame(
  root: RefObject<HTMLElement | null>,
  bindings: readonly Binding<ShortcutCommand>[],
  openSwitcher: (mode: SwitcherMode) => void,
  openChannelSettings: (channelId: string, options?: ChannelSettingsOpenOptions) => void,
  showTerminals: (channelId?: string) => void,
  openTerminal: RefObject<(options?: OpenTerminalOptions) => void>,
): WorkspaceFrame {
  const latest = useRef({ openSwitcher, openChannelSettings, showTerminals })
  latest.current = { openSwitcher, openChannelSettings, showTerminals }
  const showRowFrame = useRef(0)
  useEffect(
    () => () => {
      if (showRowFrame.current) cancelAnimationFrame(showRowFrame.current)
    },
    [],
  )
  return useMemo<WorkspaceFrame>(
    () => ({
      shortcut: (command) => labelOf(bindings, command),
      openSwitcher: (mode) => latest.current.openSwitcher(mode),
      openChannelSettings: (channelId, options) =>
        latest.current.openChannelSettings(channelId, options),
      showTerminals: (channelId) => latest.current.showTerminals(channelId),
      openTerminal: (options) => openTerminal.current(options),
      showRow: (sessionId) => {
        if (showRowFrame.current) cancelAnimationFrame(showRowFrame.current)
        showRowFrame.current = requestAnimationFrame(() => {
          showRowFrame.current = 0
          const scope = root.current
          const selector = `[data-session-row="${CSS.escape(sessionId)}"]`
          const row =
            scope?.querySelector<HTMLElement>(`.workspace-sidebar ${selector}`) ??
            scope?.querySelector<HTMLElement>(selector)
          row?.scrollIntoView({
            block: "nearest",
            behavior: reducedMotion() ? "auto" : "smooth",
          })
          row?.focus({ preventScroll: true })
        })
      },
    }),
    [bindings, openTerminal, root],
  )
}

const moves: Partial<Record<ShortcutCommand, Direction>> = {
  moveLeft: "left",
  moveRight: "right",
  moveUp: "up",
  moveDown: "down",
}

function useWorkspaceKeys(
  own: Partial<Record<ShortcutCommand, () => boolean | void>>,
  paused: boolean,
  before: ((command: ShortcutCommand) => void) | undefined,
  leavePlaces: () => void,
  onPage: () => boolean,
  pageContext: PageKeyContext,
  openTerminalShell: () => void,
  activeChannel: () => string | undefined,
) {
  const { keyboard } = useBrowserRuntime()
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const focused = () => selectFocusedPaneKey(store.getState())
  const focusAt = (index: number) => {
    const panes = selectPanes(store.getState())
    const pane = panes ? panesOf(panes)[index] : undefined
    if (!pane) return false
    const already = pane.key === focused()
    dispatch(focusPane({ pane: pane.key }))
    keyboard.takeFromPages()
    if (already) focusInFront(document, performanceFocusClock)
  }
  const focusBeside = (step: -1 | 1) => {
    const panes = selectPanes(store.getState())
    if (!panes) return false
    const order = panesOf(panes)
    const at = order.findIndex((pane) => pane.key === panes.focused)
    return focusAt(Math.min(Math.max(at + step, 0), order.length - 1))
  }
  useKeyBindings(workspaceShortcuts, (command) => {
    if (selectWorkspaceKeysSuspended(store.getState())) return false
    const role = pageKey(command, pageContext)
    if (!onPage()) {
      before?.(command)
      return run(command)
    }
    if (role === "declined") return false
    const done = run(command)
    if (done !== false && role === "leaves") leavePlaces()
    return done
  })
  function run(command: ShortcutCommand): boolean | void {
    const handler = own[command]
    if (handler) return handler()
    if (paused) return false
    const direction = moves[command]
    if (direction) {
      const pane = focused()
      if (pane !== null) dispatch(nudgePane({ pane, direction }))
      return
    }
    switch (command) {
      case "toggleSidebar":
        dispatch(toggleSidebar())
        return
      case "newSession":
        dispatch(newSession())
        return
      case "newTerminal":
        openTerminalShell()
        return
      case "newSessionBeside":
      case "splitRight":
        dispatch(newSession({ beside: "right", channelId: activeChannel() }))
        return
      case "splitDown":
        dispatch(newSession({ beside: "bottom", channelId: activeChannel() }))
        return
      case "closePane":
        dispatch(closeInFront())
        return
      case "focusPane1":
      case "focusPane2":
      case "focusPane3":
      case "focusPane4":
        return focusAt(Number(command.slice(-1)) - 1)
      case "focusPrevious":
        return focusBeside(-1)
      case "focusNext":
        return focusBeside(1)
      case "toggleChatDetails": {
        const pane = focused()
        if (pane === null) return false
        dispatch(toggleChatDetails({ pane, instant: true }))
        return
      }
      default:
        return false
    }
  }
}

function useMotionShape(...columns: boolean[]): { shape: string; columns: string } {
  const panes = usePaintedWithPanes(selectPaneShape, paneBoxFrame)
  return { shape: panes, columns: columns.join(",") }
}

const drawnWidth = (root: HTMLElement | null, selector: string) =>
  root?.querySelector<HTMLElement>(selector)?.offsetWidth ?? 0

function useReviewOpen() {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  useEffect(() => {
    let asked: string | null = null
    const openAsked = () => {
      if (asked === null) return
      if (!reviewWaitsIn(asked)) {
        asked = null
        return
      }
      const state = store.getState()
      if (!selectSession(state, asked) && !selectDraft(state, asked)) return
      const sessionId = asked
      asked = null
      void dispatch(openSession({ sessionId }))
    }
    const unsubscribe = store.subscribe(openAsked)
    const stopReview = desktopEventBus.on("open-review", (conversationId) => {
      if (conversationId.length > 0) asked = conversationId
      openAsked()
    })
    return () => {
      unsubscribe()
      stopReview()
    }
  }, [dispatch, store])
}

function useShownArrangement(region: SidebarRegion) {
  const dispatch = useWorkspaceDispatch()
  useEffect(() => {
    dispatch(arrangementShown({ arrangement: region.arrangement }))
    return () => {
      dispatch(arrangementShown({ arrangement: null }))
    }
  }, [dispatch, region.arrangement])
}

function useShownPanel(open: boolean) {
  const dispatch = useWorkspaceDispatch()
  useEffect(() => {
    dispatch(panelShown({ open }))
  }, [dispatch, open])
}

function useWorkspaceChrome(region: SidebarRegion) {
  const chrome = usePaintedWithPanes(selectChrome, paneBoxFrame)
  const sidebarOpen = drawn(chrome.sidebar)
  const listDrawn = useWorkspaceSelector(selectSessionListOpen)
  const listOpen = region.sessionList && listDrawn
  const view = useWorkspaceSelector(selectView)
  const fullWidth = useWindowWidth()
  const sidebarWidth = columnWidth(
    chrome.sidebarWidth ?? region.sidebar.defaultWidth,
    region.sidebar.limits,
    fullWidth,
  )
  const listWidth = region.sessionList
    ? columnWidth(chrome.sessionListWidth, sessionListLimits, fullWidth)
    : 0
  const [panelPlace, setPanelPlace] = usePanelPreference()
  const [panelMaximized, setPanelMaximized] = useState(false)
  const panelOpen = region.rightPanel !== false && panelPlace.open
  if (!panelOpen && panelMaximized) setPanelMaximized(false)
  usePanelHeldByChat(panelMaximized, setPanelMaximized)
  usePanelAsked(panelPlace, setPanelPlace)
  usePanelSet(panelPlace, setPanelPlace)
  const panelDrawnWidth = panelWidth(panelPlace.width, fullWidth)
  const windowWidth = fullWidth - (panelOpen ? panelDrawnWidth : 0)
  const panelRef = useRef(panelPlace)
  panelRef.current = panelPlace
  const togglePanel = useCallback(() => {
    setPanelMaximized(false)
    setPanelPlace({ ...panelRef.current, open: !panelRef.current.open })
  }, [setPanelPlace])
  const resizePanel = useCallback(
    (width: number) => {
      const next = clampPanel(width)
      if (next !== panelRef.current.width)
        setPanelPlace({ ...panelRef.current, width: next })
    },
    [setPanelPlace],
  )
  const closePanel = useCallback(
    () => setPanelPlace({ ...panelRef.current, open: false }),
    [setPanelPlace],
  )
  const toggleMaximized = useCallback(() => setPanelMaximized((value) => !value), [])
  const dockPanel = useCallback(() => setPanelMaximized(false), [])
  return {
    sidebarOpen,
    listOpen,
    listedChannel: listOpen ? view.channelId : null,
    sidebarWidth,
    listWidth,
    windowWidth,
    fullWidth,
    panelOpen,
    panelMaximized,
    panelWidth: panelDrawnWidth,
    setPanelMaximized,
    togglePanel,
    resizePanel,
    closePanel,
    toggleMaximized,
    dockPanel,
  }
}

function usePanelHeldByChat(maximized: boolean, setMaximized: (value: boolean) => void) {
  const store = useWorkspaceStore()
  useEffect(() => {
    if (!maximized) return
    const held = store.getState()
    return store.subscribe(() => {
      const now = store.getState()
      if (
        selectInFront(now) !== selectInFront(held) ||
        !sameContent(now.workspace.content, held.workspace.content)
      )
        setMaximized(false)
    })
  }, [store, maximized, setMaximized])
}

function usePanelAsked(place: PanelPlace, setPlace: (place: PanelPlace) => void) {
  const asked = useWorkspaceSelector(selectPanelAsked)
  const answered = useRef(asked)
  const latest = useRef(place)
  latest.current = place
  useEffect(() => {
    if (asked === answered.current) return
    answered.current = asked
    if (!latest.current.open) setPlace({ ...latest.current, open: true })
  }, [asked, setPlace])
}

function usePanelSet(place: PanelPlace, setPlace: (place: PanelPlace) => void) {
  const set = useWorkspaceSelector(selectPanelSet)
  const answered = useRef(set.count)
  const latest = useRef(place)
  latest.current = place
  useEffect(() => {
    if (set.count === answered.current) return
    answered.current = set.count
    if (latest.current.open !== set.open) setPlace({ ...latest.current, open: set.open })
  }, [set, setPlace])
}

function useColumnDrag(
  region: SidebarRegion,
  root: RefObject<HTMLDivElement | null>,
  listOpen: boolean,
  sidebarWidth: number,
) {
  const dispatch = useWorkspaceDispatch()
  const sidebarFrom = useRef<number | null>(0)
  const listFrom = useRef<number | null>(0)
  const sidebarNow = useRef(sidebarWidth)
  sidebarNow.current = sidebarWidth
  const limits = region.sidebar.limits
  const onSidebarDragStart = useCallback(() => {
    sidebarFrom.current = sidebarNow.current
  }, [])
  const onSidebarDragMove = useCallback(
    (delta: number) => {
      const { open, width } = draggedEdge(sidebarFrom.current, delta, limits)
      if (!open) dispatch(toggleSidebar({ open: false }))
      else dispatch(resizeSidebar({ width }))
    },
    [dispatch, limits],
  )
  const onListDragStart = useCallback(() => {
    listFrom.current = listOpen ? drawnWidth(root.current, ".workspace-list") : null
  }, [listOpen, root])
  const onListDragMove = useCallback(
    (delta: number) => {
      const { open, width } = draggedEdge(listFrom.current, delta, sessionListLimits)
      if (open !== listOpen) dispatch(toggleSessionList({ open }))
      if (open) dispatch(resizeSessionList({ width }))
    },
    [dispatch, listOpen],
  )
  return { onSidebarDragStart, onSidebarDragMove, onListDragStart, onListDragMove }
}

function useWorkspaceSwitcher(
  region: SidebarRegion,
  root: RefObject<HTMLDivElement | null>,
  togglePanel: () => void,
  dockPanel: () => void,
  leavePlaces: () => void,
  onPage: () => boolean,
  goBackOrForward: TrailControls["go"],
) {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const resolveFailure = useResolveFailure()
  const [switcher, setSwitcher] = useState<SwitcherMode | null>(null)
  const [channelSettings, setChannelSettings] = useState<ChannelSettingsRequest | null>(
    null,
  )
  const channelSettingsOpening = useRef(0)
  useEffect(() => () => resolveTerminalOpenFailures(resolveFailure), [resolveFailure])
  const openChannelSettings = useCallback(
    (channelId: string, options: ChannelSettingsOpenOptions = {}) => {
      if (!selectChannel(store.getState(), channelId)) return
      channelSettingsOpening.current += 1
      setChannelSettings({
        opening: channelSettingsOpening.current,
        channelId,
        page: options.page,
        home:
          options.home ?? root.current?.closest<HTMLElement>("[data-surface]") ?? null,
        onClosed: options.onClosed,
      })
    },
    [root, store],
  )
  const focusFrame = useRef(0)
  useEffect(
    () => () => {
      if (focusFrame.current) cancelAnimationFrame(focusFrame.current)
    },
    [],
  )
  const scheduleFocus = useCallback((run: () => void) => {
    if (focusFrame.current) cancelAnimationFrame(focusFrame.current)
    focusFrame.current = requestAnimationFrame(() => {
      focusFrame.current = 0
      run()
    })
  }, [])
  const showTerminals = useCallback(
    (channelId?: string) => {
      leavePlaces()
      dockPanel()
      const workspace = store.getState().workspace
      const liveChannels = new Set(workspace.channels.map((channel) => channel.id))
      const targetChannel = firstShellChannel(
        workspace.terminals,
        channelId,
        liveChannels,
      )
      if (region.sessionList && targetChannel !== undefined) {
        dispatch(showContent({ content: "panes" }))
        dispatch(chooseChannel({ channelId: targetChannel }))
        scheduleFocus(() => {
          const row = root.current?.querySelector<HTMLElement>(
            '[data-list-group="terminals"] [data-terminal-row], [data-terminal-row]',
          )
          row?.scrollIntoView({
            block: "nearest",
            behavior: reducedMotion() ? "auto" : "smooth",
          })
          row?.focus({ preventScroll: true })
        })
        return
      }
      if (
        !region.sessionList &&
        region.sidebar.variant === "tree" &&
        region.sidebar.view === undefined &&
        targetChannel !== undefined
      ) {
        dispatch(toggleSidebar({ open: true }))
        dispatch(toggleChannel({ channelId: targetChannel, open: true }))
        scheduleFocus(() => {
          const row =
            root.current?.querySelector<HTMLElement>(
              `[data-terminal-row][data-parent="${CSS.escape(targetChannel)}"]`,
            ) ?? root.current?.querySelector<HTMLElement>("[data-terminal-row]")
          row?.scrollIntoView({
            block: "nearest",
            behavior: reducedMotion() ? "auto" : "smooth",
          })
          row?.focus({ preventScroll: true })
        })
        return
      }
      setSwitcher("open")
    },
    [dispatch, dockPanel, leavePlaces, region, root, scheduleFocus, store],
  )
  const openTerminalRef = useRef<(options?: OpenTerminalOptions) => void>(() => undefined)
  const frame = useWindowFrame(
    root,
    workspaceShortcuts,
    setSwitcher,
    openChannelSettings,
    showTerminals,
    openTerminalRef,
  )
  const activeChannel = () => region.activeChannel?.(store.getState())
  const openTerminalShell = useWindowOpenTerminal(frame, activeChannel)
  openTerminalRef.current = openTerminalShell
  const goWithKeys = (direction: TrailDirection) => {
    if (terminalTakesControl() || !keysReach(root.current, store.getState())) return false
    goBackOrForward(direction)
  }
  const viewOpen = useWorkspaceSelector(selectWorkspaceKeysSuspended)
  const inert = viewOpen
  useWorkspaceKeys(
    inert
      ? {}
      : {
          switcher: () => setSwitcher((open) => (open ? null : "open")),
          openBeside: () =>
            switcher ? false : setSwitcher(dispatch(canOpenBeside()) ? "split" : "open"),
          toggleSessionList: () => {
            if (!region.sessionList) return false
            dispatch(toggleSessionList())
          },
          togglePanel: () => {
            if (switcher || region.rightPanel === false) return false
            togglePanel()
          },
          goBack: () => goWithKeys("back"),
          goForward: () => goWithKeys("forward"),
          showOverview: () => {
            if (switcher) return false
            dispatch(region.showAgents?.() ?? showContent({ content: "agents" }))
          },
          ...(region.newItem
            ? {
                newSession: () => {
                  if (switcher || !region.newItem) return false
                  dispatch(region.newItem())
                },
              }
            : {}),
          search: () => {
            if (switcher) return false
            if (!region.sessionList) return setSwitcher("open")
            dispatch(toggleSessionList({ open: true }))
            scheduleFocus(() =>
              root.current
                ?.querySelector<HTMLInputElement>(".workspace-search input")
                ?.focus(),
            )
          },
        },
    switcher !== null || inert,
    inert ? undefined : dockPanel,
    leavePlaces,
    onPage,
    { sessionList: region.sessionList },
    openTerminalShell,
    activeChannel,
  )
  const onPickSwitcher = (row: SwitcherRow, asked: boolean) => {
    setSwitcher(null)
    leavePlaces()
    const beside = asked && dispatch(canOpenBeside())
    if (row.kind === "session") {
      dispatch(
        beside
          ? openBeside({ sessionId: row.session.id })
          : openSession({ sessionId: row.session.id }),
      )
    } else if (row.kind === "channel") {
      dispatch(openChannel({ channelId: row.channel.id, beside }))
    } else if (row.kind === "terminal") {
      dispatch(
        beside
          ? openTerminalBeside({ terminalId: row.terminal.id })
          : openTerminal({ terminalId: row.terminal.id }),
      )
    } else if (row.kind === "app") {
      dispatch(
        openAppView({ app: row.entry, beside: asked || row.entry.opens === "beside" }),
      )
    } else if (row.kind === "newTerminal") {
      openTerminalShell({ channelId: row.channelId, beside })
    } else {
      const draftId = dispatch(
        newSession({
          channelId: row.channelId,
          beside: beside ? "right" : undefined,
          fresh: Boolean(row.text),
        }),
      )
      if (draftId && row.text) dispatch(sendOrKeep(draftId, row.text))
    }
  }
  return {
    switcher,
    setSwitcher,
    channelSettings,
    setChannelSettings,
    frame,
    onPickSwitcher,
  }
}

export interface WorkspaceWindowModel {
  region: SidebarRegion
  hostKind: HostKind
  browserSurface: boolean
  theme: DesktopThemeId
  root: RefObject<HTMLDivElement | null>
  store: DesktopStore
  escapeScopes: EscapeScopes
  frame: WorkspaceFrame
  peek: EdgePeekControls
  shape: string
  openColumns: string
  splitPanes: SplitPanesSource
  sidebarView: SidebarView
  trail: TrailControls
  sidebarOpen: boolean
  listOpen: boolean
  listedChannel: string | null
  sidebarWidth: number
  listWidth: number
  windowWidth: number
  fullWidth: number
  switcher: SwitcherMode | null
  channelSettings: ChannelSettingsRequest | null
  onToggleSidebar: () => void
  onToggleSessionList: () => void
  onRevealSidebar: () => void
  onCloseSwitcher: () => void
  onCloseChannelSettings: () => void
  onPickSwitcher: (row: SwitcherRow, beside: boolean) => void
  onSidebarDragStart: () => void
  onSidebarDragMove: (delta: number) => void
  onListDragStart: () => void
  onListDragMove: (delta: number) => void
  panelOpen: boolean
  panelMaximized: boolean
  panelWidth: number
  onTogglePanel: () => void
  onTogglePanelMaximized: () => void
  onNewSession: () => void
  onPanelDragStart: () => void
  onPanelDragMove: (delta: number) => void
}

export function useWorkspaceWindow({
  region,
  hostKind,
  browserSurface,
}: {
  region: SidebarRegion
  hostKind: HostKind
  browserSurface: boolean
}): WorkspaceWindowModel {
  useReviewOpen()
  useShownArrangement(region)
  const root = useRef<HTMLDivElement>(null)
  const theme = defaultDesktopTheme
  const store = useWorkspaceStore()
  const chrome = useWorkspaceChrome(region)
  const { showLibrary, showApp } = region
  const libraryPlace = useMemo(
    () =>
      showLibrary ? (at?: LibraryOpening) => store.dispatch(showLibrary(at)) : undefined,
    [showLibrary, store],
  )
  const appPlace = useMemo(
    () => (showApp ? (appId: string) => store.dispatch(showApp(appId)) : undefined),
    [showApp, store],
  )
  const sidebarView = useSidebarViewState(chrome.dockPanel, libraryPlace, appPlace)
  const { dispatch: sidebarViewDispatch } = sidebarView
  const leavePlaces = useCallback(
    () => sidebarViewDispatch({ type: "workspaceMoved" }),
    [sidebarViewDispatch],
  )
  const trail = useWindowTrail(region.placeInFront ?? workspacePlace, sidebarView)
  useShownPanel(chrome.panelOpen)
  const shownPage = onPageView(sidebarView.state)
  const onPage = useRef(shownPage)
  useLayoutEffect(() => {
    onPage.current = shownPage
  }, [shownPage])
  const isOnPage = useCallback(() => onPage.current, [])
  const dragging = useColumnDrag(region, root, chrome.listOpen, chrome.sidebarWidth)
  const switching = useWorkspaceSwitcher(
    region,
    root,
    chrome.togglePanel,
    chrome.dockPanel,
    leavePlaces,
    isOnPage,
    trail.go,
  )
  usePanelEscape(root, chrome.panelMaximized, chrome.setPanelMaximized, isOnPage)
  const panelDrag = usePanelDrag(chrome.panelWidth, chrome.resizePanel, chrome.closePanel)
  useFocusFollowsPane(store, root, performanceFocusClock)
  const splitPanes = useMemo(() => workspaceSplitPanes(store), [store])
  const dragOptions = useMemo(workspaceDragOptions, [])
  useSplitPanesDrag(root, splitPanes, dragOptions)
  const peek = useEdgePeek(!chrome.sidebarOpen, chrome.sidebarOpen)
  const [escapeScopes] = useState<EscapeScopes>(() => new Map())
  useWidgetEscape({ store, root, scopes: escapeScopes })
  const { shape, columns: openColumns } = useMotionShape(
    chrome.sidebarOpen,
    chrome.listOpen,
    chrome.panelOpen,
  )
  const dispatch = useWorkspaceDispatch()
  const onToggleSidebar = useCallback(() => dispatch(toggleSidebar()), [dispatch])
  const onToggleSessionList = useCallback(() => dispatch(toggleSessionList()), [dispatch])
  const onNewSession = useCallback(() => dispatch(newSession()), [dispatch])
  const onRevealSidebar = useCallback(
    () => dispatch(toggleSidebar({ open: true })),
    [dispatch],
  )
  const { setSwitcher, setChannelSettings } = switching
  const onCloseSwitcher = useCallback(() => setSwitcher(null), [setSwitcher])
  const onCloseChannelSettings = useCallback(
    () => setChannelSettings(null),
    [setChannelSettings],
  )
  return {
    region,
    hostKind,
    browserSurface,
    theme,
    root,
    store,
    escapeScopes,
    frame: switching.frame,
    peek,
    shape,
    openColumns,
    splitPanes,
    sidebarView,
    trail,
    sidebarOpen: chrome.sidebarOpen,
    listOpen: chrome.listOpen,
    listedChannel: chrome.listedChannel,
    sidebarWidth: chrome.sidebarWidth,
    listWidth: chrome.listWidth,
    windowWidth: chrome.windowWidth,
    fullWidth: chrome.fullWidth,
    switcher: switching.switcher,
    channelSettings: switching.channelSettings,
    onToggleSidebar,
    onToggleSessionList,
    onRevealSidebar,
    onCloseSwitcher,
    onCloseChannelSettings,
    onPickSwitcher: switching.onPickSwitcher,
    panelOpen: chrome.panelOpen,
    panelMaximized: chrome.panelMaximized,
    panelWidth: chrome.panelWidth,
    onTogglePanel: chrome.togglePanel,
    onTogglePanelMaximized: chrome.toggleMaximized,
    onNewSession,
    ...panelDrag,
    ...dragging,
  }
}

function usePanelEscape(
  root: RefObject<HTMLElement | null>,
  maximized: boolean,
  setMaximized: (value: boolean) => void,
  onPage: () => boolean,
) {
  useEffect(() => {
    if (!maximized) return
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return
      if (root.current?.closest("[inert]") || onPage()) return
      if (
        event.target instanceof Element &&
        event.target.closest('[role="dialog"], [role="menu"], [role="listbox"]')
      )
        return
      event.preventDefault()
      setMaximized(false)
    }
    window.addEventListener("keydown", onKeyDown, true)
    return () => window.removeEventListener("keydown", onKeyDown, true)
  }, [root, maximized, setMaximized, onPage])
}

function usePanelDrag(width: number, resize: (width: number) => void, close: () => void) {
  const from = useRef(0)
  const now = useRef(width)
  now.current = width
  const onPanelDragStart = useCallback(() => {
    from.current = now.current
  }, [])
  const onPanelDragMove = useCallback(
    (delta: number) => {
      const { open, width } = draggedEdge(from.current, -delta, {
        min: PANEL_MIN_WIDTH,
        max: PANEL_MAX_WIDTH,
      })
      if (!open) close()
      else resize(width)
    },
    [close, resize],
  )
  return { onPanelDragStart, onPanelDragMove }
}
