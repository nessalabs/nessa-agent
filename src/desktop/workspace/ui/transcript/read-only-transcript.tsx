import type { Activity, Message as MessageValue } from "../../model/transcript"
import { LiveRow } from "./live-row"
import { Message } from "./message"
import "./transcript.css"

export function ReadOnlyTranscript({
  sessionId = "",
  messages,
  activity,
}: {
  sessionId?: string
  messages: readonly MessageValue[]
  activity: Activity | null
}) {
  return (
    <div className="workspace-transcript" data-read-only>
      <div className="workspace-transcript-inner">
        {messages.map((message) => (
          <Message
            key={message.id}
            sessionId={sessionId}
            message={message}
            isNew={false}
          />
        ))}
        <LiveRow activity={activity} after={messages} />
      </div>
    </div>
  )
}
