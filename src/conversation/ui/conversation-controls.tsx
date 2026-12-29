import { historyExtent, historyNotices, type Conversation } from "../model"

export function ConversationControls({ conversation }: { conversation: Conversation }) {
  return (
    <div className="flex flex-col gap-3 text-sm">
      {historyNotices(historyExtent(conversation.remote)).map((notice) => (
        <p key={notice.kind} role="status">
          {notice.text}
        </p>
      ))}
      {conversation.cancellationStatus ? (
        <p role="status">
          {conversation.cancellationStatus === "cancelling" ? "Cancelling…" : "Cancelled"}
        </p>
      ) : null}
    </div>
  )
}
