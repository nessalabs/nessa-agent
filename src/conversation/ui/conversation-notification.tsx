import {
  RefusedAgentSetup,
  SelectedAgentSetup,
} from "../../onboarding/ui/selected-agent-setup"
import { SendFailure } from "./send-failure"
import { executionTargets } from "@nessa/client/internal"
import { AgentNotification } from "@nessa-ui/react/agent-notification"
import type { Conversation } from "../model"
import {
  controlConversation,
  followConversation,
  retryFailedTurn,
  failedTurnDiscarded,
  canSendAgain,
} from "../adapters/store/slice"
import { useConversationDispatch } from "../adapters/store/hooks"
import { conversationNotice } from "./notification"
import type { SessionPhase } from "../../session"

export function ConversationNotification({
  conversation,
  connection,
  gatewayAvailable,
}: {
  conversation: Conversation
  connection: { phase: SessionPhase; detail: string; retry: () => void }
  gatewayAvailable: boolean
}) {
  const dispatch = useConversationDispatch()
  if (connection.phase === "reconnecting")
    return (
      <AgentNotification
        className="mb-2"
        state="reconnecting"
        description="Restoring the gateway connection. Messages are not resent."
      />
    )
  if (connection.phase === "error")
    return (
      <AgentNotification
        className="mb-2"
        state="disconnected"
        description={connection.detail || "The local server could not be reached."}
        onRetry={connection.retry}
      />
    )
  const targets = conversation.serverConversationId
    ? executionTargets({
        sessionId: conversation.serverConversationId,
        messages: conversation.turns.flatMap((turn) =>
          turn.turnId ? [{ turnId: turn.turnId }] : [],
        ),
        pending: [],
      })
    : []
  const notice = conversationNotice(conversation)
  if (!notice)
    return conversation.turns.length === 0 && conversation.selection?.agent ? (
      <SelectedAgentSetup agent={conversation.selection.agent} />
    ) : null
  if (notice.retry?.kind === "draft") {
    const turnId = notice.retry.turnId
    const failed = conversation.turns.find((turn) => turn.id === turnId)
    return (
      <>
        <SendFailure
          details={
            failed?.from === "user"
              ? (failed.diagnostic?.message ?? failed.error ?? notice.description)
              : notice.description
          }
          summary={failed?.from === "user" && failed.model ? failed.error : undefined}
          code={failed?.from === "user" ? failed.diagnostic?.code : undefined}
          pending={
            !gatewayAvailable ||
            Boolean(conversation.controlPending) ||
            !canSendAgain(conversation, turnId)
          }
          onRetry={() => void dispatch(retryFailedTurn({ id: conversation.id, turnId }))}
          onDiscard={() => dispatch(failedTurnDiscarded({ id: conversation.id, turnId }))}
        />
        {failed?.from === "user" &&
        failed.failure === "agent-not-configured" &&
        failed.diagnostic?.agent ? (
          <RefusedAgentSetup
            key={turnId}
            refused={failed.diagnostic.agent}
            next={conversation.stagedModel?.agent}
          />
        ) : null}
      </>
    )
  }

  return (
    <AgentNotification
      className="mb-2"
      state="disconnected"
      title={notice.title}
      description={notice.description}
      retryLabel={
        notice.retry?.kind === "refresh" ? "Refresh conversation" : "Retry message"
      }
      retryPending={!gatewayAvailable || Boolean(conversation.controlPending)}
      onRetry={
        notice.retry
          ? () => {
              if (notice.retry?.kind === "submission") {
                const target = targets.find(
                  (target) =>
                    target.turnId ===
                    (notice.retry?.kind === "submission"
                      ? notice.retry.executionId
                      : undefined),
                )
                if (!target) return
                void dispatch(
                  controlConversation({
                    id: conversation.id,
                    control: { kind: "retry", target },
                  }),
                )
              } else {
                void dispatch(followConversation(conversation.id))
              }
            }
          : undefined
      }
    />
  )
}
