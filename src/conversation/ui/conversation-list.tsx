import * as React from "react"
import { Archive, SquarePen, Trash2 } from "lucide-react"
import {
  ConversationHistory,
  conversationAvatarSeed,
  type ConversationHistoryAction,
} from "@nessa-ui/react/conversation-history"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { UndoCard } from "@nessa-ui/react/undo-card"

import {
  archiveConversation,
  deleteConversation,
  followConversations,
} from "../adapters/store/history"
import { useConversationDispatch, useConversationSelector } from "../adapters/store/hooks"
import { canUseGateway } from "../../session"
import {
  rosterRows,
  rosterSelection,
  type RosterTarget,
  UNTITLED,
} from "../application/queries/roster"

const rowActionList: readonly ConversationHistoryAction[] = [
  { id: "archive", label: "Archive", icon: <Archive aria-hidden="true" /> },
  {
    id: "delete",
    label: "Delete",
    icon: <Trash2 aria-hidden="true" />,
    tone: "destructive",
  },
]
const rowActions = () => rowActionList

const verb = { archive: "Archived", unarchive: "Unarchived", delete: "Deleted" }

export function ConversationList({
  onSelect,
  onNew,
}: {
  onSelect: (target: RosterTarget) => void
  onNew: () => void
}) {
  const [query, setQuery] = React.useState("")
  const [announcement, setAnnouncement] = React.useState("")
  const dispatch = useConversationDispatch()
  const tabs = useConversationSelector((state) => state.conversation)
  const history = useConversationSelector((state) => state.conversationHistory)
  const gatewayAvailable = useConversationSelector((state) =>
    canUseGateway(state.session),
  )
  React.useEffect(() => dispatch(followConversations()), [dispatch, gatewayAvailable])
  const leaving = React.useMemo(() => new Set(history.leavingIds), [history.leavingIds])
  const leftOut = React.useMemo(
    () => new Set([...history.archivedIds, ...leaving, ...history.deletedIds]),
    [history.archivedIds, leaving, history.deletedIds],
  )
  const rows = React.useMemo(
    () => rosterRows(tabs.conversations, history.rows ?? [], leftOut, query),
    [tabs.conversations, history.rows, leftOut, query],
  )
  const targets = new Map(rows.map((row) => [row.id, row.target]))
  const titles = new Map(rows.map((row) => [row.id, row.title]))

  async function act(serverConversationId: string, actionId: string, title?: string) {
    const named = title ?? titles.get(serverConversationId) ?? UNTITLED
    const archive = actionId === "archive" || actionId === "unarchive"
    if (!archive && actionId !== "delete") return
    const result = archive
      ? await dispatch(
          archiveConversation({
            serverConversationId,
            archived: actionId === "archive",
            title: named,
          }),
        )
      : await dispatch(deleteConversation({ serverConversationId, title: named }))
    const done = result.meta.requestStatus === "fulfilled" && result.payload !== false
    if (done)
      setAnnouncement(
        (previous) =>
          `${verb[actionId as keyof typeof verb]} ${named}${previous.endsWith("\u200b") ? "" : "\u200b"}`,
      )
  }

  const empty =
    query.trim() !== ""
      ? "No results"
      : history.rows !== null
        ? "No conversations yet"
        : !gatewayAvailable
          ? "Connecting…"
          : history.failure !== null
            ? "Conversations could not be loaded"
            : "Loading conversations…"
  const status = [
    history.commandError,
    history.rows !== null && history.failure !== null
      ? "The list could not be refreshed, so it may be out of date."
      : null,
    history.rows !== null && !history.complete
      ? "Not every conversation is shown."
      : null,
  ]
    .filter(Boolean)
    .join(" ")
  const [shownStatus, setShownStatus] = React.useState("")
  React.useEffect(() => setShownStatus(status), [status])
  return (
    <div className="relative flex min-h-0 flex-1 flex-col font-sans">
      <ConversationHistory
        conversations={rows}
        value={rosterSelection(tabs.conversations, tabs.activeId)}
        onValueChange={(id) => {
          const target = targets.get(id)
          if (target) onSelect(target)
        }}
        rowActions={rowActions}
        onRowAction={(id, actionId) => void act(id, actionId)}
        query={query}
        onQueryChange={setQuery}
        searchPlaceholder="Search"
        emptyMessage={empty}
        className="[&_input[type=search]]:pe-10"
      />
      <p
        role="status"
        className={`m-0 px-2 nessa-text-2 text-muted-foreground ${
          shownStatus ? "pt-2" : "h-0 overflow-hidden"
        }`}
      >
        {shownStatus}
      </p>
      {history.undoable && !leaving.has(history.undoable.serverConversationId) && (
        <UndoCard
          key={history.undoable.serverConversationId}
          className="nessa-undo-card mx-2.5 mt-2 mb-2.5 shrink-0"
          action="Archived"
          title={history.undoable.title}
          leading={
            <RandomAvatar
              seed={conversationAvatarSeed({ id: history.undoable.serverConversationId })}
            />
          }
          onUndo={() => {
            const { serverConversationId, title } = history.undoable ?? {}
            if (serverConversationId) void act(serverConversationId, "unarchive", title)
          }}
        />
      )}
      <p role="status" className="sr-only">
        {announcement}
      </p>
      <button
        type="button"
        aria-label="New conversation"
        title="New conversation"
        onClick={onNew}
        className="absolute top-0.5 right-0.5 inline-flex size-8 cursor-pointer items-center justify-center rounded-full border-0 bg-transparent p-0 text-(--nessa-chat-accent-ink) hover:bg-accent focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
      >
        <SquarePen aria-hidden="true" className="size-4" />
      </button>
    </div>
  )
}
