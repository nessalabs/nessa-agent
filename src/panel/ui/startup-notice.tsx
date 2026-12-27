import { AgentNotification } from "@nessa-ui/react/agent-notification"
import { TRY_AGAIN_HINT, startupSentence, type GatewayStartupStatus } from "../../startup"

export function startupNotice(
  status: GatewayStartupStatus | undefined,
  onRetry: () => void,
): React.ReactNode {
  if (!status || status.state === "unavailable") return null
  const sentence = startupSentence(status)
  if (!sentence) return null
  if (status.state === "starting")
    return (
      <AgentNotification className="mb-2" state="reconnecting" description={sentence} />
    )
  return (
    <AgentNotification
      className="mb-2"
      state="disconnected"
      title={sentence}
      description={TRY_AGAIN_HINT}
      retryLabel="Try again"
      onRetry={onRetry}
    />
  )
}
