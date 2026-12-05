import { useCallback, useMemo, useRef, useState } from "react"
import { sharedBoard } from "../../issues/model/board-key"
import type { ChatsSort } from "../../issues/model/project-chats"
import { ChatsList } from "../../issues/ui/project-chats"
import { IssuesView } from "../../issues/ui/issues-view"
import {
  placeTabLabel,
  ProjectTabList,
  TabButton,
  useTabWidth,
} from "../../issues/ui/project-page"
import "../../issues/ui/project-page.css"
import { useWorkspaceSelector } from "../../workspace"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import { lostAccess } from "../adapters/shares-gateway"
import { OwnerMark, ReadFailure } from "../../teams"
import {
  accessLabels,
  listedChats,
  subjectName,
  type Share,
  type ShareAccess,
  type ShareSubject,
} from "../model/shares"
import { AccessEnded, useSharedViewer } from "./shared-access"
import {
  useReceivedShares,
  useSharedProjectChats,
  useShareCandidates,
} from "./shares-context"

type SharedTab = "chats" | "tasks"

const tabs: readonly SharedTab[] = ["chats", "tasks"]

/**
 * A project someone shared with the person, as the owner's project page
 * shows it with only the tabs a share gives: Chats, with the lead chat as
 * its coordinator, and Tasks, the owner's board for this project. Chats are
 * the guest chats `share.chats` listed and open in the window's one chat
 * view; tasks open in the one issue view at the share's access. New chats,
 * new tabs and browser tabs are the owner's and are not offered.
 */
export function SharedProject({
  channelId,
  share: opened,
  onOpenChat,
  onClose,
}: {
  channelId: string
  share: Share | undefined
  onOpenChat: (conversationId: string) => void
  onClose: () => void
}) {
  const work = { kind: "channel", id: channelId } as const
  const { share, viewer, ended, refuse } = useSharedViewer(work, opened)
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
  onRefused,
  onOpenChat,
}: {
  channelId: string
  share: Share
  owner: ShareSubject
  viewer: ShareAccess
  onRefused: () => void
  onOpenChat: (conversationId: string) => void
}) {
  const listed = useSharedProjectChats(channelId)
  const { reread } = useReceivedShares()
  const guests = useWorkspaceSelector((root) => root.workspace.guests)
  const sessions = useMemo(
    () => listedChats(guests, listed.read, share.lead),
    [guests, listed.read, share.lead],
  )
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const [front, setFront] = useState<SharedTab>("chats")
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
  const board = sharedBoard(owner, LOCAL_GATEWAY_ID, channelId)
  const name = share.title ?? "Untitled project"
  const ownerName = subjectName(owner, known)
  const tabId = (tab: SharedTab) => `project-tab-${channelId}-${tab}`
  return (
    <div
      className="project-page"
      data-shared-project={channelId}
      data-access={viewer}
      data-front={front}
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
          share.lead === undefined ? null : (
            <ChatsList
              project={channelId}
              sessions={sessions}
              lead={share.lead}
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
            nameOf={(personId) => subjectName({ kind: "person", id: personId }, known)}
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
