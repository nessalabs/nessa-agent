import { useCallback, useMemo, useRef, useState } from "react"
import { sharedBoard } from "../../issues/model/board-key"
import type { ChatsSort } from "../../issues/model/project-chats"
import { ChatsList } from "../../issues/ui/project-chats"
import { IssuesView } from "../../issues/ui/issues-view"
import { TabButton } from "../../issues/ui/tab-button"
import { placeTabLabel } from "../../issues/ui/tab-label"
import { ProjectTabList, useTabWidth } from "../../issues/ui/tab-list"
import "../../issues/ui/project-page.css"
import { takeKeyboardFromPages } from "../../browser/page-keyboard"
import { useKeyBindings } from "../../adapters/key-bindings"
import { keepFocusIn } from "../../issues/ui/keep-focus"
import { numberKeys, tabNumberOf } from "../../issues/ui/tab-keys"
import { useWorkspaceSelector } from "../../workspace"
import { useWorkspaceStore } from "../../workspace/adapters/store/hooks"
import { selectWindowWidget } from "../../workspace/adapters/store/selectors"
import { keysReach } from "../../workspace/ui/keys-in-front"
import { LOCAL_GATEWAY_ID, qualifyEntityId } from "../../workspace/model/gateway-id"
import { lostAccess } from "../adapters/shares-gateway"
import { OwnerMark, ReadFailure } from "../../teams"
import {
  accessLabels,
  listedChats,
  type Share,
  type ShareAccess,
  type ShareSubject,
} from "../model/shares"
import { AccessEnded, placeNames, SharedAway, useSharedViewer } from "./shared-access"
import { useShareCandidates, type SharedPlace } from "./shares-context"

type SharedTab = "chats" | "tasks"

const tabs: readonly SharedTab[] = ["chats", "tasks"]

export function SharedProject({
  channelId,
  gatewayId,
  share: opened,
  onOpenChat,
  onClose,
}: {
  channelId: string
  gatewayId?: string
  share: Share | undefined
  /** Opens one of its chats, by the session id the window holds it under. */
  onOpenChat: (sessionId: string) => void
  onClose: () => void
}) {
  const work = { kind: "project", id: channelId } as const
  const { share, viewer, ended, refuse, place } = useSharedViewer(work, opened, gatewayId)
  const [front, setFront] = useState<SharedTab>("chats")
  if (ended)
    return (
      <AccessEnded title={share?.title} endsAtMs={share?.endsAtMs} onClose={onClose} />
    )
  if (!share?.owner || !viewer) return null
  return (
    <SharedProjectPage
      channelId={channelId}
      share={share}
      owner={share.owner}
      viewer={viewer}
      place={place}
      front={front}
      onFront={setFront}
      onRefused={refuse}
      onOpenChat={onOpenChat}
    />
  )
}

/** The page while a share reaches the project: it mounts and unmounts with its tab strip. */
function SharedProjectPage({
  channelId,
  share,
  owner,
  viewer,
  place,
  front,
  onFront: setFront,
  onRefused,
  onOpenChat,
}: {
  channelId: string
  share: Share
  owner: ShareSubject
  viewer: ShareAccess
  place: SharedPlace
  /** The tab in front, kept by the page's owner so it outlives an ended share given back. */
  front: SharedTab
  onFront: (tab: SharedTab) => void
  onRefused: () => void
  onOpenChat: (sessionId: string) => void
}) {
  const listed = place.projectChats(channelId)
  const { gatewayId, reread } = place
  const guests = useWorkspaceSelector((root) => root.workspace.guests)
  const qualified = useCallback(
    (conversationId: string) => qualifyEntityId(gatewayId, conversationId),
    [gatewayId],
  )
  const sessions = useMemo(
    () => listedChats(guests, listed.read, share.lead, qualified),
    [guests, listed.read, share.lead, qualified],
  )
  const lead = share.lead === undefined ? undefined : qualified(share.lead)
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const [page, setPage] = useState<string | null>(null)
  const [sort, setSort] = useState<ChatsSort>("activity")
  const refused = useCallback(
    (_issueId: string, error: unknown) => {
      if (lostAccess(error)) onRefused()
    },
    [onRefused],
  )
  const strip = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLDivElement>(null)
  const width = useTabWidth(strip, tabs.length)
  const choose = (tab: SharedTab) => {
    if (tab === "tasks" && front === "tasks") setPage(null)
    setFront(tab)
  }
  const root = useRef<HTMLDivElement>(null)
  const store = useWorkspaceStore()
  useKeyBindings(
    numberKeys,
    (command) => {
      const now = store.getState()
      if (!root.current || !keysReach(root.current, now) || selectWindowWidget(now))
        return false
      const tab = tabs[(tabNumberOf(command) ?? 0) - 1]
      if (tab === undefined || tab === front) return
      const keep = keepFocusIn(root.current)
      choose(tab)
      takeKeyboardFromPages()
      keep()
    },
    { over: true },
  )
  const board = sharedBoard(owner, gatewayId, channelId)
  const name = share.title ?? "Untitled project"
  const names = placeNames(place, owner, known)
  const ownerName = names.owner
  const tabId = (tab: SharedTab) => `project-tab-${channelId}-${tab}`
  return (
    <div
      ref={root}
      className="project-page"
      data-shared-project={channelId}
      data-access={viewer}
      data-front={front}
      data-shared-gateway={gatewayId === LOCAL_GATEWAY_ID ? undefined : gatewayId}
    >
      <ProjectTabList
        strip={strip}
        list={list}
        name={name}
        ids={tabs}
        front={front}
        width={width}
        onChoose={(tab) => choose(tab as SharedTab)}
        before={
          <div
            className="shared-project-name"
            data-shared-project-name
            title={`${ownerName}’s project · ${accessLabels[viewer]}`}
          >
            <span className="project-tab-icon">
              <OwnerMark owner={owner} name={ownerName} />
            </span>
            <span className="shared-project-title">{name}</span>
            <span className="shared-project-access">{accessLabels[viewer]}</span>
            {place.away ? <SharedAway name={place.title} what="project" /> : null}
          </div>
        }
        after={<span className="project-tabs-space" data-tauri-drag-region />}
      >
        {tabs.map((tab) => {
          const label = placeTabLabel(tab)
          return (
            <TabButton
              key={tab}
              project={channelId}
              id={tab}
              selected={front === tab}
              label={label.text}
              icon={label.icon}
              onSelect={() => choose(tab)}
            />
          )
        })}
      </ProjectTabList>
      <div
        className="project-tab-body nessa-inset-panel"
        role="tabpanel"
        id={`project-panel-${channelId}`}
        aria-labelledby={tabId(front)}
      >
        {front === "chats" ? (
          listed.read === undefined &&
          listed.failedSeq === undefined &&
          lead === undefined ? null : (
            <ChatsList
              project={qualified(channelId)}
              sessions={sessions}
              lead={lead}
              sort={sort}
              onSort={setSort}
              onPick={onOpenChat}
              onOpen={onOpenChat}
              notice={
                listed.failedSeq === undefined ? undefined : (
                  <ReadFailure
                    text="This project’s chats couldn’t be read."
                    retry={reread}
                  />
                )
              }
            />
          )
        ) : (
          <IssuesView
            key={`${share.revision} ${viewer}`}
            project={board}
            page={page}
            viewer={viewer}
            nameOf={names.of}
            whose={name}
            away={place.away}
            onOpenPage={setPage}
            onClosePage={() => setPage(null)}
            onOpenThread={onOpenChat}
            onRefused={refused}
          />
        )}
      </div>
    </div>
  )
}
