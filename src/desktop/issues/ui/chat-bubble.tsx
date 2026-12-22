import { MessageCircle } from "lucide-react"
import { IconButton } from "../../ui/icon-button"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  chatStanding,
  hideArtifactChat,
  showArtifactChat,
} from "../adapters/store/project-tabs-commands"
import type { ArtifactTab } from "../model/project-tabs"

export function ChatBubble({ space, tab }: { space: string; tab: ArtifactTab }) {
  const dispatch = useWorkspaceDispatch()
  const { sessionId, shown } = tab.chat
  const standing = useWorkspaceSelector((root) => chatStanding(root.workspace, sessionId))
  if (tab.gone && !shown && standing === "deleted") return null
  const unknown = standing === "unknown"
  return (
    <IconButton
      icon={<MessageCircle aria-hidden="true" />}
      label={shown ? "Hide chat" : unknown ? "Chat not loaded yet" : "Show chat"}
      className="artifact-chat-bubble"
      aria-expanded={shown}
      disabled={!shown && unknown}
      onClick={() =>
        dispatch(
          shown ? hideArtifactChat(space, tab.id) : showArtifactChat(space, tab.id),
        )
      }
    />
  )
}
