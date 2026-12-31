import { MicOff } from "lucide-react"
import { AgentNotification } from "@nessa-ui/react/agent-notification"
import type { DictationNotice } from "../../dictation/model/dictation"

export function SpeechNotice({
  notice,
  onDismiss,
}: {
  notice: DictationNotice
  onDismiss: () => void
}) {
  return (
    <AgentNotification
      className="mb-2"
      state="disconnected"
      icon={MicOff}
      title={notice.title}
      description={notice.body}
      dismissLabel="Dismiss"
      onDismiss={onDismiss}
    />
  )
}
