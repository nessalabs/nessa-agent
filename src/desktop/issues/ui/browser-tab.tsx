import { useCallback, useLayoutEffect } from "react"
import { useDispatch } from "react-redux"
import {
  type BrowserControls,
  type BrowserLocation,
  type BrowserPicture,
  BrowserView,
} from "../../browser/browser-view"
import { hasNativeHost } from "../../../host/window"
import { previewLink } from "../../workspace/adapters/store/link-commands"
import { useCloudBrowserSource } from "../../workspace/ui/chrome/cloud-browser-source"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import type { BrowserTab as BrowserTabEntry } from "../model/project-tabs"
import { leadOf } from "../adapters/store/project-tabs-root"
import { openTabFrom } from "../adapters/store/link-landing"
import { askInNewChat, selectTab } from "../adapters/store/project-tabs-commands"
import { SampleBrowser } from "../../browser/sample-browser"
import { projectMockOn } from "../../model/project-mock"
import { issuesActions } from "../adapters/store/issues-store"
import { focusPane } from "../../workspace/adapters/store/commands"
import { headerBar } from "../../workspace/ui/panes/header-bar"
import { ClosePaneButton } from "../../workspace/ui/panes/pane-header-frame"
import { IconButton } from "../../ui/icon-button"
import { type PageSlotAt, SlottedPage } from "../../browser/page-slot"
import type { TabPageEvent } from "../model/tab-pages"
import { BrowserTabAsks } from "../../workspace/ui/transcript/browser-approval"
import { useStartChat } from "./use-start-chat"
import { hostOf } from "./tab-ids"

type BrowserTabProps = {
  project: string
  tab: BrowserTabEntry
  parkedKey?: string
  ownTab: boolean
  onFavicon: (tab: string, icon: string | null | undefined) => void
  onPage: (event: TabPageEvent) => void
  controlRef: (controls: BrowserControls | null) => void
}

export function BrowserTab(props: BrowserTabProps) {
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
  const startChat = useStartChat()
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const source = useCloudBrowserSource(tab.origin ?? lead ?? null)
  const moved = useCallback(
    (location: BrowserLocation | null) => {
      if (!location?.url) {
        onFavicon(tab.id, undefined)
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
      onFavicon(tab.id, location.parked ? undefined : location.favicon)
      onPage({
        kind: "moved",
        tab: tab.id,
        url: location.url,
        audible: location.audible === true,
      })
      const title = location.title || hostOf(location.url)
      const at = {
        url: location.url,
        title,
        ...(location.cloud === undefined ? {} : { cloud: location.cloud }),
      }
      dispatch(
        parkedKey
          ? issuesActions.parkedRetitled({ key: parkedKey, ...at })
          : issuesActions.browserMoved({
              project,
              tab: tab.id,
              ...at,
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
  const ask = (query: string) => startChat(askInNewChat(project, query))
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
        workspaceDispatch(
          openTabFrom(project, { url, private: priv === true, origin: tab.origin }),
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
            issuesActions.parkedRetitled({
              key: parkedKey,
              url,
              title,
              private: priv,
              ...(priv && tab.cloud !== undefined ? { cloud: tab.cloud } : {}),
            }),
          )
          return
        }
        dispatch(issuesActions.browserPrivacy({ project, tab: tab.id, private: priv }))
        if (!priv)
          dispatch(issuesActions.browserMoved({ project, tab: tab.id, url, title }))
      }}
      onOpenHistory={() => dispatch(issuesActions.historyOpened({ project }))}
      onOpenBookmarks={() => dispatch(issuesActions.bookmarksOpened({ project }))}
      onAsk={ask}
      {...pane}
      aria-label={tab.title ?? "Browser"}
    />
  )
}
