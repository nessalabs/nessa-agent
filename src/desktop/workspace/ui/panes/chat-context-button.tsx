import { IconButton } from "../../../ui/icon-button"
import { useWorkspaceFrame } from "../workspace-frame"

export function ChatContextButton({
  shown,
  controls,
  onToggle,
}: {
  shown: boolean
  controls: string
  onToggle: () => void
}) {
  const frame = useWorkspaceFrame()
  return (
    <IconButton
      icon="chatContext"
      label={shown ? "Hide chat details" : "Chat details"}
      shortcut={frame.shortcut("toggleChatDetails")}
      draggable={false}
      aria-expanded={shown}
      aria-haspopup="dialog"
      aria-controls={shown ? controls : undefined}
      data-chat-context-button
      onClick={(event) => {
        event.stopPropagation()
        onToggle()
      }}
    />
  )
}
