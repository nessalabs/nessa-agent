import { MessageCircle } from "lucide-react"
import { useEffect } from "react"
import { IconButton } from "../../ui/icon-button"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  hideArtifactChat,
  holdsChat,
  learnChatFate,
  readsChats,
  showArtifactChat,
} from "../adapters/store/project-tabs-commands"
import { chatStanding, type ArtifactTab, type ChatStanding } from "../model/project-tabs"
import { useStartChat } from "./use-start-chat"

const labels: Readonly<Record<ChatStanding, string>> = {
  there: "Show chat",
  deleted: "Show chat",
  unlisted: "This chat isn't in your list",
  unknown: "Chat not loaded yet",
}

export function ChatBubble({ space, tab }: { space: string; tab: ArtifactTab }) {
  const dispatch = useWorkspaceDispatch()
  const startChat = useStartChat()
  const { sessionId, shown } = tab.chat
  const held = useWorkspaceSelector((root) => holdsChat(root.workspace, sessionId))
  const readable = useWorkspaceSelector(
    (root) => sessionId !== null && readsChats(root.workspace, sessionId),
  )
  const { id } = tab
  useEffect(() => {
    if (sessionId !== null && !held && readable)
      void dispatch(learnChatFate(space, id, sessionId))
  }, [dispatch, space, id, sessionId, held, readable])
  const standing = chatStanding(tab, held)
  if (tab.gone && !shown && standing !== "there") return null
  return (
    <IconButton
      icon={<MessageCircle aria-hidden="true" />}
      label={shown ? "Hide chat" : labels[standing]}
      className="artifact-chat-bubble"
      aria-expanded={shown}
      disabled={!shown && (standing === "unknown" || standing === "unlisted")}
      onClick={() =>
        shown
          ? dispatch(hideArtifactChat(space, tab.id))
          : startChat(showArtifactChat(space, tab.id))
      }
    />
  )
}
