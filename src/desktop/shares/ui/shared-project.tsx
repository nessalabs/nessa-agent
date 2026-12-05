import { useCallback, useMemo, useState, type CSSProperties } from "react"
import { sharedBoard } from "../../issues/model/board-key"
import type { ChatsSort } from "../../issues/model/project-chats"
import { tabWidth } from "../../issues/model/tab-width"
import { ChatsList } from "../../issues/ui/project-chats"
import { IssuesView } from "../../issues/ui/issues-view"
import { placeTabLabel, TabButton } from "../../issues/ui/project-page"
import "../../issues/ui/project-page.css"
import { useWorkspaceSelector } from "../../workspace"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import { lostAccess } from "../adapters/shares-gateway"
import { subjectName, type Share } from "../model/shares"
import { AccessEnded, useSharedViewer } from "./shared-access"
import { useSharedProjectChats, useShareCandidates } from "./shares-context"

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
  const listed = useSharedProjectChats(channelId)
  const guests = useWorkspaceSelector((root) => root.workspace.guests)
  const sessions = useMemo(() => Object.values(guests), [guests])
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const [front, setFront] = useState<SharedTab>("chats")
  const [page, setPage] = useState<string | null>(null)
  const [sort, setSort] = useState<ChatsSort>("activity")
  const refused = useCallback(
    (_issueId: string, error: unknown) => {
      if (lostAccess(error)) refuse()
    },
    [refuse],
  )
  const owner = share?.owner
  if (ended)
    return (
      <AccessEnded title={share?.title} endsAtMs={share?.endsAtMs} onClose={onClose} />
    )
  if (!share || !owner || !viewer) return null
  const board = sharedBoard(owner, LOCAL_GATEWAY_ID, channelId)
  const name = share.title ?? "Untitled project"
  const tabId = (tab: SharedTab) => `project-tab-${channelId}-${tab}`
  return (
    <div
      className="project-page"
      data-shared-project={channelId}
      data-access={viewer}
      data-front={front}
    >
      <div className="project-tabs">
        <div
          className="project-tabs-list"
          style={{ "--project-tab-width": `${tabWidth.widest}px` } as CSSProperties}
          role="tablist"
          aria-label={name}
          onKeyDown={(event) => {
            if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return
            event.preventDefault()
            const by = event.key === "ArrowRight" ? 1 : tabs.length - 1
            const next = tabs[(tabs.indexOf(front) + by) % tabs.length] as SharedTab
            setFront(next)
            const list = event.currentTarget
            requestAnimationFrame(() =>
              list.querySelector<HTMLElement>(`[data-tab="${next}"]`)?.focus(),
            )
          }}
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
                onSelect={() => {
                  setFront(tab)
                  if (tab === "tasks" && front === "tasks") setPage(null)
                }}
              />
            )
          })}
        </div>
        <span className="project-tabs-space" data-tauri-drag-region />
      </div>
      <div
        className="project-tab-body nessa-inset-panel"
        role="tabpanel"
        id={`project-panel-${channelId}`}
        aria-labelledby={tabId(front)}
      >
        {front === "chats" ? (
          listed === undefined ? null : (
            <ChatsList
              project={channelId}
              sessions={sessions}
              lead={share.lead}
              sort={sort}
              onSort={setSort}
              onPick={onOpenChat}
              onOpen={onOpenChat}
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
