import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import { RefusedAgentSetup } from "../../../onboarding/ui/selected-agent-setup"
import { agentForProvider } from "../../model/composer-options"
import { SendFailure } from "../../../conversation"
import { useRetryMessage } from "./decisions/decision-answers"
import { discardUnsent } from "../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../adapters/store/hooks"
import { useNextModel, useRememberedValue } from "../adapters/store/remembered-session"
import { selectFailedMessage } from "../adapters/store/selectors"
import {
  answerUnconfirmed,
  commentOnlyShareSentence,
  failureCopy,
  resendable,
} from "./failure-copy"
import { useOwnerName } from "./panes/use-viewer"
import { agentName, agentOf } from "../model/workspace-index"
import type { AgentId } from "../../../onboarding/model/onboarding"

const boatRecoverySurface = lazySurface("Boat sign-in", () => import("./boat-recovery"))

/**
 * What a chat's dock offers for its refused message: only a way to fix
 * where it was refused (the agent's setup, Boat's connection). The message
 * itself says it did not go, and offers Send again and Dismiss, right under
 * it in the transcript (`UnsentRow`).
 */
export function WorkspaceSendRecovery({ sessionId }: { sessionId: string }) {
  const live = useWorkspaceSelector((state) => selectFailedMessage(state, sessionId))
  const message = useRememberedValue(sessionId, live)
  if (!message || message.delivery?.state !== "failed") return null
  const { diagnostic, reason, model } = message.delivery
  const agent = model ? agentForProvider(model.provider) : undefined
  return (
    <>
      {reason === "agent-not-configured" && agent ? (
        <RefusedSetup sessionId={sessionId} messageId={message.id} refused={agent} />
      ) : null}
      {diagnostic?.code === "environment_not_configured" ? <BoatRecovery /> : null}
    </>
  )
}

/**
 * The overview's reply pill, which shows no transcript, acts on the refused
 * message from a card above it.
 */
export function WorkspaceSendFailure({ sessionId }: { sessionId: string }) {
  const dispatch = useWorkspaceDispatch()
  const retry = useRetryMessage(sessionId)
  const live = useWorkspaceSelector((state) => selectFailedMessage(state, sessionId))
  const message = useRememberedValue(sessionId, live)
  const ownerName = useOwnerName(sessionId)
  if (!message || message.delivery?.state !== "failed") return null
  const { diagnostic, reason, model } = message.delivery
  const agent = model ? agentForProvider(model.provider) : undefined
  const commentOnly = diagnostic?.code === "share_comment_only"
  const commentOnlyText = commentOnly ? commentOnlyShareSentence(ownerName) : undefined
  return (
    <>
      <SendFailure
        heading={message.delivery.answerUnconfirmed ? answerUnconfirmed : undefined}
        details={commentOnlyText ?? diagnostic?.message ?? failureCopy(reason)}
        code={diagnostic?.code}
        summary={
          message.delivery.answerUnconfirmed
            ? "Check the chat before answering again."
            : (commentOnlyText ??
              (diagnostic?.code === "agent_sign_in_required" && model
                ? `${agentName(agentOf(model))} isn’t signed in where this chat runs.`
                : failureCopy(reason)))
        }
        onRetry={resendable(message.delivery) ? () => void retry(message.id) : undefined}
        onDiscard={() => dispatch(discardUnsent({ sessionId, messageId: message.id }))}
      />
      {reason === "agent-not-configured" && agent ? (
        <RefusedSetup sessionId={sessionId} messageId={message.id} refused={agent} />
      ) : null}
      {diagnostic?.code === "environment_not_configured" ? <BoatRecovery /> : null}
    </>
  )
}

/** The refused message's setup card, for the agent of the chat's next model. */
function RefusedSetup({
  sessionId,
  messageId,
  refused,
}: {
  sessionId: string
  messageId: string
  refused: AgentId
}) {
  const next = useNextModel(sessionId)
  return (
    <RefusedAgentSetup
      key={messageId}
      refused={refused}
      next={next ? agentOf(next) : undefined}
    />
  )
}

function BoatRecovery() {
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <boatRecoverySurface.Surface />
      </Suspense>
    </SurfaceBoundary>
  )
}
