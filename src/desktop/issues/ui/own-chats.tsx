import { useMemo } from "react"
import { useNow } from "../../../clock"
import { chatCard } from "../../chat-card/model/chat-card-mark"
import { ListRow } from "../../ui/list-row"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { sessionTime } from "../../workspace/model/time-labels"
import { AgentTile } from "../../workspace/ui/chrome/agent-tile"
import { useReminders } from "../../reminders"
import { chatsShown, statusWords } from "../model/project-chats"

export function OwnChats({
  project,
  onOpen,
}: {
  project: string
  onOpen: (sessionId: string) => void
}) {
  const sessions = useWorkspaceSelector((root) => root.workspace.sessions)
  const now = useNow(30_000)
  const { reminders } = useReminders()
  const shown = useMemo(
    () =>
      chatsShown(
        Object.values(sessions).filter(({ id }) => !reminders.has(id)),
        project,
        6,
      ),
    [sessions, project, reminders],
  )
  if (shown.length === 0) return null
  return (
    <>
      <h2 className="project-new-tab-head">Recent</h2>
      <div className="project-new-tab-recent">
        {shown.map((session) => (
          <ListRow
            key={session.id}
            as="button"
            className="project-new-tab-row"
            data-row="chat"
            {...chatCard(session.id, "pointer")}
            leading={<AgentTile model={session.model} size={18} />}
            title={session.title.trim() ? session.title : "New chat"}
            meta={
              session.status === "idle"
                ? sessionTime(session.updatedAt, now)
                : statusWords[session.status]
            }
            onClick={() => onOpen(session.id)}
          />
        ))}
      </div>
    </>
  )
}
