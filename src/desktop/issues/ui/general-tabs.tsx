import {
  useMemo,
  useState,
  type CSSProperties,
  type PointerEvent,
  type ReactElement,
} from "react"
import { createPortal } from "react-dom"
import { Button } from "@nessa-ui/react/button"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { chatCard } from "../../chat-card/model/chat-card-mark"
import { useBookmarks } from "../../browser/bookmarks"
import { bookmarkAddress, bookmarkFor, canBookmark } from "../../browser/model/bookmarks"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { IconButton } from "../../ui/icon-button"
import { tooltip } from "../../ui/tooltip"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import { SessionMenuItems } from "../../workspace/ui/session-actions"
import { useSessionRowActions } from "../../workspace/ui/session-row-actions"
import { useSidebarView } from "../../workspace"
import { ChatSign } from "../../workspace/ui/chrome/chat-sign"
import { selectHasChatSign } from "../../workspace/adapters/store/selectors"
import { showContent } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  issuesActions,
  selectIssuesShown,
  shownTab,
} from "../adapters/store/issues-store"
import {
  askAboutPage,
  openGeneralSpace,
  parkSpace,
  selectTab,
  showProject,
} from "../adapters/store/project-tabs-commands"
import {
  cloudAddressOf,
  isGeneral,
  lonePage,
  spacesOf,
  waitingSpacesOf,
} from "../model/general-tabs"
import { pinnedFirst } from "../model/pinned-spaces"
import { librarySpace } from "../model/space"
import {
  frontTab,
  leadTab,
  noTabs,
  shownFront,
  type BrowserTab,
  type ProjectTab,
  type ProjectTabs,
} from "../model/project-tabs"
import { useStripShown } from "./strip-shown"
import { useTabLabel } from "./tab-label"
import { selectMayOpen } from "../adapters/store/places-slice"
import { type WithIssues, useIssuesSelector } from "./issues-selector"
import { PlayingSign, usePlacesPlaying } from "./kept-pages"
import { PageRowCard, usePageRowCard, type PageRowHover } from "./page-row-card"
import { dragRow, type RowDrop } from "./recents-drag"

export function GeneralTabs({ active }: { active: boolean }) {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const projects = useWorkspaceSelector(
    (root) => (root as unknown as WithIssues).issues.places.projects,
  )
  const parking = useWorkspaceSelector(
    (root) => (root as unknown as WithIssues).issues.places.parking,
  )
  const pinned = useWorkspaceSelector(
    (root) => (root as unknown as WithIssues).issues.places.pinned,
  )
  const spaces = useMemo(
    () => pinnedFirst(spacesOf(projects, parking), pinned),
    [projects, parking, pinned],
  )
  const waiting = useWorkspaceSelector(
    (root) => (root as unknown as WithIssues).issues.places.waiting,
  )
  const loose = spaces.filter((space) => !pinned.includes(space))
  const pages = usePageRowCard((space) => lonePage(projects[space]))
  const shown = useWorkspaceSelector((root) =>
    selectIssuesShown(root as unknown as WithIssues),
  )
  const libraryTabs = projects[librarySpace] ?? noTabs
  const [open, setOpen] = useState(true)
  const [ghost, setGhost] = useState<{
    label: string
    x: number
    y: number
    drop: RowDrop | null
  } | null>(null)
  const go = () => {
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(showContent({ content: "panes" }))
  }
  const closeSpace = (space: string) => dispatch(issuesActions.spaceClosed({ space }))
  const ask = (space: string, url: string) => {
    go()
    pages.hover.press()
    dispatch(askAboutPage(space, url))
  }
  return (
    <>
      <div className="issues-side-head" data-plain="" data-recents-zone="">
        <SectionFold
          id="issues-side-tabs"
          label="Recents"
          open={open}
          onToggle={() => setOpen((was) => !was)}
        />
        {loose.length > 0 || libraryTabs.tabs.length > 0 ? (
          <button
            type="button"
            className="issues-side-clear"
            onClick={() => {
              const unseen = waitingSpacesOf(waiting).filter(
                (space) => !pinned.includes(space),
              )
              for (const space of new Set([librarySpace, ...loose, ...unseen]))
                closeSpace(space)
            }}
          >
            Clear
          </button>
        ) : null}
        <IconButton
          className="issues-side-new"
          icon="add"
          size="tab"
          label="New tab"
          tone="faint"
          {...tooltip("New tab")}
          onClick={() => {
            go()
            dispatch(openGeneralSpace())
          }}
        />
      </div>
      <ul
        className="issues-side-nav"
        aria-labelledby="issues-side-tabs"
        hidden={!open}
        data-recents-zone=""
      >
        {libraryTabs.tabs.length > 0 ? (
          <GeneralRow
            space={librarySpace}
            tabs={libraryTabs}
            parked={undefined}
            current={
              shown.kind === "project" &&
              shown.project === librarySpace &&
              libraryTabs.front !== leadTab
            }
            onOpen={() => {
              go()
              dispatch(showProject(librarySpace))
              const at = frontTab(libraryTabs) ?? libraryTabs.tabs.at(-1)
              if (at) dispatch(selectTab(librarySpace, at.id))
            }}
            onClose={() => closeSpace(librarySpace)}
          />
        ) : null}
        {spaces.map((space) => (
          <GeneralRow
            key={space}
            space={space}
            tabs={projects[space] ?? noTabs}
            parked={parking.parked.find((each) => each.project === space)?.tab}
            current={active && shown.kind === "project" && shown.project === space}
            onOpen={() => {
              go()
              dispatch(showProject(space))
            }}
            onClose={() => closeSpace(space)}
            pinned={pinned.includes(space)}
            onPin={(next) => dispatch(issuesActions.spacePinned({ space, pinned: next }))}
            hover={pages.hover}
            onAsk={(url) => ask(space, url)}
            onDrag={(event, label) =>
              dragRow(event, {
                space,
                label,
                onGhost: (at) => setGhost(at ? { ...at, label } : null),
                onDrop: (drop) => {
                  if (drop.kind === "top") {
                    go()
                    dispatch(
                      issuesActions.spaceMerged({ from: space, into: drop.project }),
                    )
                  } else if (drop.kind === "park") {
                    go()
                    dispatch(parkSpace(space, drop.project))
                  } else dispatch(issuesActions.spaceMoved({ space, before: drop.space }))
                },
              })
            }
          />
        ))}
      </ul>
      {pages.shown ? (
        <PageRowCard
          key={pages.shown.space}
          shown={pages.shown}
          pinned={pinned.includes(pages.shown.space)}
          onPin={(space, next) =>
            dispatch(issuesActions.spacePinned({ space, pinned: next }))
          }
          onAsk={ask}
        />
      ) : null}
      {ghost && (ghost.drop === null || ghost.drop.kind === "before")
        ? createPortal(
            <div
              className="project-park-ghost"
              style={{ left: ghost.x, top: ghost.y + 22 }}
            >
              {ghost.label}
            </div>,
            document.body,
          )
        : null}
    </>
  )
}

function GeneralRow({
  space,
  tabs,
  parked,
  current,
  onOpen,
  onClose,
  onDrag,
  pinned = false,
  onPin,
  hover,
  onAsk,
}: {
  space: string
  tabs: ProjectTabs
  parked: ProjectTab | undefined
  current: boolean
  onOpen: () => void
  onClose: () => void
  onDrag?: (event: PointerEvent<HTMLElement>, label: string) => void
  pinned?: boolean
  onPin?: (pinned: boolean) => void
  hover?: PageRowHover
  onAsk?: (url: string) => void
}) {
  const front = shownFront(tabs, true) ?? tabs.tabs[0] ?? parked
  const label = useTabLabel(space, front, undefined)
  const more = tabs.tabs.length - 1
  const page = lonePage(tabs)
  const chat = front?.kind === "chat" && more <= 0 ? front.sessionId : undefined
  const isSigned = useWorkspaceSelector(
    (state) => chat !== undefined && selectHasChatSign(state, chat),
  )
  const playing = usePlacesPlaying().has(space)
  const signs = Number(isSigned) + Number(pinned) + Number(playing)
  const row = (
    <SidebarMenuItem
      size="xs"
      className="issues-side-row"
      data-row=""
      isActive={current}
      style={
        {
          "--issues-count-chars":
            more > 0
              ? Math.max(2, String(more + 1).length) + Number(playing) * 3
              : signs * 2.5,
        } as CSSProperties
      }
      aria-current={current ? "page" : undefined}
      icon={
        <span className="issues-side-slot">
          {more > 0 && space !== librarySpace ? (
            <SpaceStack space={space} tabs={tabs} front={front} />
          ) : (
            label.icon
          )}
        </span>
      }
      trailing={
        <span className="issues-side-space-end">
          {more > 0 ? (
            <span
              className="issues-side-space-count"
              data-signs={playing ? "" : undefined}
              aria-label={`${more + 1} tabs${playing ? ", playing sound" : ""}`}
            >
              {playing ? <PlayingSign /> : null}
              {more + 1}
            </span>
          ) : signs > 0 ? (
            <span className="issues-side-space-count" data-signs="">
              {playing ? <PlayingSign /> : null}
              {chat ? <ChatSign sessionId={chat} /> : null}
              {pinned ? (
                <DesktopIcon
                  name="pin"
                  size={13}
                  role="img"
                  aria-hidden={false}
                  aria-label="Pinned"
                />
              ) : null}
            </span>
          ) : null}
          <IconButton icon="close" size="tab" label="Close" onClick={onClose} />
        </span>
      }
      data-space={space}
      {...(chat ? chatCard(chat, "side") : {})}
      {...hover?.row(space)}
      onPointerDown={(event: PointerEvent<HTMLElement>) => {
        hover?.press()
        onDrag?.(event, label.text)
      }}
      onClick={onOpen}
    >
      {label.text}
    </SidebarMenuItem>
  )
  return front?.kind === "chat" && tabs.tabs.length <= 1 ? (
    <ChatRowMenu
      sessionId={front.sessionId}
      onOpen={onOpen}
      onClose={onClose}
      {...(pinned && onPin ? { onUnpin: () => onPin(false) } : {})}
    >
      {row}
    </ChatRowMenu>
  ) : (
    <ContextMenu>
      <ContextMenuTrigger asChild>{row}</ContextMenuTrigger>
      <ContextMenuContent>
        <MenuItem onSelect={onOpen}>
          <DesktopIcon name="open" />
          Open
        </MenuItem>
        {onPin ? (
          <MenuItem onSelect={() => onPin(!pinned)}>
            <DesktopIcon name={pinned ? "unpin" : "pin"} />
            {pinned ? "Unpin" : "Pin"}
          </MenuItem>
        ) : null}
        {page ? <PageRowItems page={page} onAsk={onAsk} /> : null}
        <MenuItem onSelect={onClose}>
          <DesktopIcon name="close" />
          {more > 0 ? "Close tabs" : "Close tab"}
        </MenuItem>
      </ContextMenuContent>
    </ContextMenu>
  )
}

function PageRowItems({
  page,
  onAsk,
}: {
  page: BrowserTab
  onAsk?: (url: string) => void
}) {
  const { items, status, store } = useBookmarks()
  const saved = bookmarkFor(items, page.url)
  const address = bookmarkAddress(page.url, cloudAddressOf(page))
  const fits = status === "ready" && canBookmark(address, store.limits.address)
  return (
    <>
      <MenuItem
        disabled={!saved && !fits}
        onSelect={() => {
          if (saved) store.change([{ kind: "delete", id: saved.id }])
          else store.save(page.url, page.title)
        }}
      >
        <DesktopIcon name="bookmark" />
        {saved ? "Remove bookmark" : "Bookmark"}
      </MenuItem>
      {onAsk ? (
        <MenuItem onSelect={() => onAsk(cloudAddressOf(page) ?? page.url)}>
          <DesktopIcon name="newSession" />
          Ask about this page
        </MenuItem>
      ) : null}
    </>
  )
}

function ChatRowMenu({
  sessionId,
  onOpen,
  onClose,
  onUnpin,
  children,
}: {
  sessionId: string
  onOpen: () => void
  onClose: () => void
  onUnpin?: () => void
  children: ReactElement
}) {
  const actions = useSessionRowActions(sessionId)
  return (
    <ContextMenu onOpenChange={actions.onMenuOpen}>
      <ContextMenuTrigger asChild ref={actions.ref}>
        {children}
      </ContextMenuTrigger>
      <ContextMenuContent onCloseAutoFocus={actions.onCloseAutoFocus}>
        <MenuItem onSelect={onOpen}>
          <DesktopIcon name="open" />
          Open
        </MenuItem>
        <MenuSeparator />
        <SessionMenuItems
          sessionId={sessionId}
          navigation={false}
          onDelete={actions.items.onDelete}
        >
          <MenuSeparator />
          {onUnpin ? (
            <MenuItem onSelect={onUnpin}>
              <DesktopIcon name="unpin" />
              Unpin from Recents
            </MenuItem>
          ) : null}
          <MenuItem onSelect={onClose}>
            <DesktopIcon name="close" />
            Close tab
          </MenuItem>
        </SessionMenuItems>
      </ContextMenuContent>
    </ContextMenu>
  )
}

function SpaceStack({
  space,
  tabs,
  front,
}: {
  space: string
  tabs: ProjectTabs
  front: ProjectTabs["tabs"][number] | undefined
}) {
  const shown = [front, ...tabs.tabs.filter((tab) => tab !== front)]
    .filter((tab) => tab !== undefined)
    .slice(0, 3)
  return (
    <span className="project-tab-stack">
      {shown.map((tab, depth) => (
        <StackFace key={tab.id} space={space} tab={tab} depth={depth} />
      ))}
    </span>
  )
}

function StackFace({
  space,
  tab,
  depth,
}: {
  space: string
  tab: ProjectTabs["tabs"][number]
  depth: number
}) {
  const label = useTabLabel(space, tab, undefined)
  return (
    <span className="project-tab-stack-face" data-depth={depth}>
      {label.icon}
    </span>
  )
}

export function useGeneralShown(): boolean {
  const shown = useWorkspaceSelector((root) =>
    selectIssuesShown(root as unknown as WithIssues),
  )
  return shown.kind === "project" && isGeneral(shown.project)
}

export function SectionFold({
  id,
  label,
  open,
  onToggle,
}: {
  id: string
  label: string
  open: boolean
  onToggle: () => void
}) {
  return (
    <button
      type="button"
      id={id}
      className="issues-side-fold"
      aria-expanded={open}
      onClick={onToggle}
    >
      {label}
      <DesktopIcon name="chevronDown" size={13} />
    </button>
  )
}

export function AddButton({ shortcut, onAdd }: { shortcut?: string; onAdd: () => void }) {
  return (
    <Button
      variant="inverse"
      size="28"
      shape="pill"
      className="issues-add"
      aria-keyshortcuts={shortcut}
      onClick={onAdd}
    >
      <DesktopIcon name="add" size={14} />
      Add
    </Button>
  )
}

export function useAddShown(project: string | null): boolean {
  return useIssuesSelector((root) => {
    if (project === null) return true
    if (!selectMayOpen(root, project, "new")) return false
    const front = shownTab(root.issues.places)
    return front?.project !== librarySpace || front.tab !== null
  })
}

export function TitlebarNewTab() {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const shown = useWorkspaceSelector((root) =>
    selectIssuesShown(root as unknown as WithIssues),
  )
  const project = shown.kind === "project" ? shown.project : null
  const strip = useStripShown(project)
  const addShown = useAddShown(project)
  if (
    !addShown ||
    strip ||
    shown.kind === "page" ||
    shown.kind === "projects" ||
    shown.kind === "all"
  )
    return null
  return (
    <AddButton
      onAdd={() => {
        if (project !== null) {
          dispatch(issuesActions.newTabAdded({ project }))
          return
        }
        sidebar?.dispatch({ type: "workspaceMoved" })
        dispatch(showContent({ content: "panes" }))
        dispatch(openGeneralSpace())
      }}
    />
  )
}
