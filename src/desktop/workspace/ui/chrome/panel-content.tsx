import {
  memo,
  Suspense,
  useEffect,
  useCallback,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react"
import { browserFavicons } from "../../../browser/favicon-cache"
import { Globe } from "lucide-react"
import { hasNativeHost } from "../../../../host"
import { workspaceActions } from "../../adapters/store/slice"
import { panelLanding, previewLink } from "../../adapters/store/link-commands"
import { useCloudBrowserSource } from "./cloud-browser-source"
import type {
  BrowserControls,
  BrowserLocation,
  BrowserProps,
} from "../../../browser/browser-view"
import { bookmarkChord } from "../../../browser/bookmarks"
import { useKeyBindings } from "../../../adapters/key-bindings"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { ChatTabs, type ChatTabItem } from "@nessa-ui/react/chat-tabs"
import { EmptyState } from "@nessa-ui/react/empty-state"
import {
  offeredBy,
  offersWindow,
  WidgetAnswerOf,
  WidgetBody,
  widgetOrigin,
  widgetTitle,
  type EscapeStack,
  type WidgetAnswer,
  type WidgetCrumb,
  type WidgetPlugin,
  type WidgetRef,
} from "../../../widgets"
import { DesktopIcon } from "../../../ui/icons"
import { panelWidgetAttribute } from "../../adapters/dom/focus"
import { panelScope, useEscapeScope } from "../../adapters/dom/widget-escape"
import {
  openBrowserTab,
  closePanelTab,
  openSession,
  showPanelTab,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import { keysReach } from "../keys-in-front"
import {
  selectFocusedSessionId,
  selectWindowWidget,
} from "../../adapters/store/selectors"
import { usePanelWidgetHost } from "../../adapters/store/widget-hosts"
import { paneItemKey, widgetItem } from "../../model/pane-item"
import {
  browserTabPlugin,
  openInPanel,
  showInPanel,
  closeInPanel,
  type ChatPanel,
} from "../../model/chat-panel"
import { IconButton } from "../../../ui/icon-button"
import { WidgetTrail } from "../panes/widget-trail"

/** A tab's id: the widget's item key, one-to-one with the widget (`pane-item.ts`). */
const tabId = (widget: WidgetRef): string => paneItemKey(widgetItem(widget))

/**
 * What the right panel shows: the focused chat's own panel (ADR 326's
 * `panel` place) — its widgets as tabs across the panel's top row, the one
 * in front drawn below — or, with none open, a note saying so. Chats have no
 * tabs; only what opens in the panel does.
 */
export const PanelContent = memo(function PanelContent({ open }: { open: boolean }) {
  const sessionId = useWorkspaceSelector(selectFocusedSessionId)
  const panels = useWorkspaceSelector((state) => state.workspace.panels)
  const dispatch = useWorkspaceDispatch()
  const [standalone, setStandalone] = useState<ChatPanel | null>(null)
  const panel =
    sessionId === null
      ? standalone
      : Object.hasOwn(panels, sessionId)
        ? panels[sessionId]
        : null
  const tabs = panel?.tabs ?? []
  const [titles, setTitles] = useState<ReadonlyMap<string, BrowserLocation>>(new Map())
  const rename = useCallback((id: string, location: BrowserLocation | null) => {
    setTitles((previous) => {
      if (!location && !previous.has(id)) return previous
      const next = new Map(previous)
      if (location) next.set(id, location)
      else next.delete(id)
      return next
    })
  }, [])
  function newTab() {
    if (sessionId !== null) dispatch(openBrowserTab(sessionId))
    else
      setStandalone(
        openInPanel(standalone ?? undefined, {
          plugin: browserTabPlugin,
          id: crypto.randomUUID(),
        }),
      )
  }
  function select(id: string, close: boolean) {
    const widget = tabs.find((tab) => tabId(tab) === id)
    if (!widget || !panel) return
    if (sessionId === null)
      setStandalone(close ? closeInPanel(panel, widget) : showInPanel(panel, widget))
    else dispatch((close ? closePanelTab : showPanelTab)({ sessionId, widget }))
  }
  // Keep each live tab's history while the panel is folded or another chat is
  // in front. Removing its tab (or its chat) unmounts and destroys the child.
  const owners: [string | null, ChatPanel][] = Object.entries(panels)
  if (standalone) owners.push([null, standalone])
  const browsers = owners.flatMap(([owner, owned]) =>
    owned.tabs
      .filter((tab) => tab.plugin === browserTabPlugin)
      .map((tab) => ({ owner, tab })),
  )
  return (
    <>
      {(panel || hasNativeHost()) && (
        <div className="workspace-panel-tabs">
          <WithTitles widgets={tabs}>
            {(labels) => (
              <ChatTabs
                label="Panel"
                variant="plain"
                tabs={tabs.map((widget, at): ChatTabItem => {
                  const id = tabId(widget)
                  const location = titles.get(id)
                  const icon = location?.parked
                    ? browserFavicons.peek(location.url)
                    : location?.favicon
                  return {
                    id,
                    title: location ? new URL(location.url).host : labels[at],
                    kind: "file",
                    icon: icon ? (
                      <img alt="" className="browser-tab-favicon" src={icon} />
                    ) : widget.plugin === browserTabPlugin ? (
                      <Globe size={16} />
                    ) : (
                      <DesktopIcon name="panelRight" size={16} />
                    ),
                    closeable: true,
                  }
                })}
                value={panel ? tabId(panel.front) : null}
                onNew={hasNativeHost() ? newTab : undefined}
                newTabLabel="New browser tab"
                onValueChange={(id) => select(id, false)}
                onClose={(id) => select(id, true)}
              />
            )}
          </WithTitles>
        </div>
      )}
      {!panel && (
        <div className="workspace-panel-body" data-panel-empty>
          <EmptyState
            variant="compact"
            className="desktop-empty-note"
            title="Nothing open"
          />
        </div>
      )}
      {panel && sessionId !== null && panel.front.plugin !== browserTabPlugin && (
        <PanelWidget
          key={tabId(panel.front)}
          sessionId={sessionId}
          widget={panel.front}
        />
      )}
      {browsers.map(({ owner, tab }) => {
        const id = tabId(tab)
        return (
          <BrowserTab
            key={id}
            sessionId={owner}
            id={id}
            page={tab.id}
            active={open && owner === sessionId && !!panel && tabId(panel.front) === id}
            rename={rename}
          />
        )
      })}
    </>
  )
})

const bookmarkKeys = [{ chord: bookmarkChord, command: "bookmarkPage" }] as const
const noKeys: typeof bookmarkKeys | readonly [] = []

function BrowserTab({
  sessionId,
  id,
  page,
  active,
  rename,
}: {
  id: string
  page: string
  active: boolean
  rename: (id: string, location: BrowserLocation | null) => void
  sessionId: string | null
}) {
  const source = useCloudBrowserSource(sessionId)
  const controls = useRef<BrowserControls>(null)
  const slot = useRef<HTMLDivElement>(null)
  const store = useWorkspaceStore()
  useKeyBindings(
    active ? bookmarkKeys : noKeys,
    () => {
      const now = store.getState()
      if (
        !keysReach(slot.current, now) ||
        selectWindowWidget(now) !== null ||
        slot.current?.closest("[data-page]")
      )
        return false
      controls.current?.bookmark?.()
    },
    { over: true },
  )
  const dispatch = useWorkspaceDispatch()
  const start = useWorkspaceSelector(({ workspace: { pageStarts } }) =>
    Object.hasOwn(pageStarts, page) ? pageStarts[page] : undefined,
  )
  useEffect(() => () => rename(id, null), [id, rename])
  return (
    <div ref={slot} className="browser-tab-slot" hidden={!active}>
      <SurfaceBoundary place="inline">
        <Suspense
          fallback={
            <div
              role="tabpanel"
              id={`chat-tab-panel-${id}`}
              aria-labelledby={`chat-tab-${id}`}
              aria-busy="true"
            />
          }
        >
          <browserView.Surface
            forwardSource={source}
            controlRef={controls}
            active={active}
            initialUrl={start?.url}
            privateTab={start?.private}
            takes={page}
            onOpenPreview={(url, priv) =>
              dispatch(previewLink({ url, private: priv, sessionId }))
            }
            onPrivateChange={(priv) =>
              dispatch(workspaceActions.panelPagePrivacy({ id: page, private: priv }))
            }
            {...(sessionId === null
              ? {}
              : {
                  onOpenTab: (url: string, priv?: boolean) =>
                    void dispatch(
                      panelLanding.open({ url, private: priv === true, sessionId }),
                    ),
                })}
            role="tabpanel"
            id={`chat-tab-panel-${id}`}
            aria-labelledby={`chat-tab-${id}`}
            onLocationChange={(location) => rename(id, location)}
          />
        </Suspense>
      </SurfaceBoundary>
    </div>
  )
}

export const browserView = lazySurface<BrowserProps>("Browser", () =>
  import("../../../browser/browser-view").then((module) => ({
    default: module.BrowserView,
  })),
)

/**
 * Each widget's title as its plugin names it (`widgetTitle`), one answer at a
 * time: every widget's answer is its own subscription (`WidgetAnswerOf`),
 * each held under its widget's key, so a tab closed or opened re-reads only
 * what moved.
 */
function WithTitles({
  widgets,
  titles = [],
  children,
}: {
  widgets: readonly WidgetRef[]
  titles?: readonly string[]
  children: (titles: readonly string[]) => ReactNode
}) {
  const next = widgets[titles.length]
  if (!next) return children(titles)
  if (next.plugin === browserTabPlugin)
    return (
      <WithTitles widgets={widgets} titles={[...titles, "Browser"]}>
        {children}
      </WithTitles>
    )
  return (
    <WidgetAnswerOf key={tabId(next)} widget={next}>
      {(answer) => (
        <WithTitles widgets={widgets} titles={[...titles, widgetTitle(answer)]}>
          {children}
        </WithTitles>
      )}
    </WidgetAnswerOf>
  )
}

/**
 * The tab in front: its widget's trail — the way back to the conversation it
 * belongs to — and, where the plugin draws one, the window (expand); then the
 * widget's host draws the rest (`WidgetBody`). Its view's steps back answer
 * Escape while focus is in the panel.
 */
const PanelWidget = memo(function PanelWidget({
  sessionId,
  widget,
}: {
  sessionId: string
  widget: WidgetRef
}) {
  const root = useRef<HTMLDivElement>(null)
  const steps = useEscapeScope(panelScope, root)
  return (
    <WidgetAnswerOf widget={widget}>
      {(answer, plugin) => (
        <PanelWidgetParts
          root={root}
          steps={steps}
          sessionId={sessionId}
          widget={widget}
          answer={answer}
          plugin={plugin}
        />
      )}
    </WidgetAnswerOf>
  )
})

function PanelWidgetParts({
  root,
  steps,
  sessionId,
  widget,
  answer,
  plugin,
}: {
  root: RefObject<HTMLDivElement | null>
  steps: EscapeStack
  sessionId: string
  widget: WidgetRef
  answer: WidgetAnswer
  plugin: WidgetPlugin | undefined
}) {
  const dispatch = useWorkspaceDispatch()
  const origin = widgetOrigin(answer)
  const title = widgetTitle(answer)
  const [crumb, setCrumb] = useState<WidgetCrumb | null>(null)
  const host = usePanelWidgetHost(sessionId, widget, origin, steps, setCrumb)
  // Back to the conversation: focused where it is, or shown in the focused pane.
  const toOrigin = useCallback(
    (origin: string) => dispatch(openSession({ sessionId: origin })),
    [dispatch],
  )
  return (
    <div
      ref={root}
      className="workspace-panel-widget"
      {...{ [panelWidgetAttribute]: tabId(widget) }}
      role="tabpanel"
      // Paired with its tab (`ChatTabs` names each tab's panel so).
      id={`chat-tab-panel-${tabId(widget)}`}
      aria-labelledby={`chat-tab-${tabId(widget)}`}
    >
      <div className="workspace-panel-widget-head">
        <WidgetTrail
          origin={origin === sessionId ? undefined : origin}
          title={title}
          onOrigin={toOrigin}
          inner={crumb}
        />
        {offersWindow(answer, offeredBy(plugin)) ? (
          <IconButton
            icon="maximize"
            label="Open in Window"
            onClick={() => host.open("window")}
          />
        ) : null}
      </div>
      <div className="workspace-panel-widget-body">
        <WidgetBody
          id={widget.id}
          place="panel"
          answer={answer}
          plugin={plugin}
          host={host}
        />
      </div>
    </div>
  )
}
