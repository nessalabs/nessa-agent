import { useSessionModels } from "../../adapters/store/remembered-session"
import { teamChat } from "../../adapters/store/profile-commands"
import { modelName } from "../../model/workspace-index"
import { useState } from "react"
import { useClipboardWrite } from "../../../../conversation"
import { DesktopIcon } from "../../../ui/icons"
import { openSettings, useOffersTeams } from "../../../settings"
import { useRetryMessage } from "../decisions/decision-answers"
import { discardUnsent } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { entry, chatGateway } from "../../application/workspace-state"
import { setupFailedFor } from "../../model/machine-setup"
import { type TurnMessage } from "../../model/transcript"
import {
  answerUnconfirmed,
  commentOnlyShareSentence,
  failureCopy,
  offersModelKeys,
  resendable,
  unsentLabel,
  waitingForTurn,
} from "../failure-copy"
import { useOwnerName } from "../panes/use-viewer"

/**
 * Why the person's message did not go, right under it, in two or three
 * words, then Send again and Dismiss, and a copy button that holds the whole
 * reason for a report. The composer below says nothing of it.
 */
export function UnsentRow({
  sessionId,
  message,
}: {
  sessionId: string
  message: TurnMessage
}) {
  const dispatch = useWorkspaceDispatch()
  const retry = useRetryMessage(sessionId)
  const models = useSessionModels(sessionId)
  const team = useWorkspaceSelector((state) => teamChat(state.workspace, sessionId))
  const write = useClipboardWrite()
  const gatewayId = useWorkspaceSelector((state) =>
    chatGateway(state.workspace, sessionId),
  )
  const setups = useWorkspaceSelector(
    (state) => entry(state.workspace.transcripts, sessionId)?.setups,
  )
  // Whether the gateway took any message of this chat's: until it has, the
  // chat's own creation is what its first message waited on.
  const answered = useWorkspaceSelector(
    (state) =>
      entry(state.workspace.transcripts, sessionId)?.messages.some(
        (each) => each.role === "user" && each.delivery === undefined,
      ) ?? false,
  )
  const ownerName = useOwnerName(sessionId)
  const teams = useOffersTeams()
  const [copied, setCopied] = useState<"done" | "failed" | null>(null)
  if (message.delivery?.state === "waiting")
    return (
      <div className="workspace-unsent" role="status" data-waiting-model="">
        <span className="workspace-unsent-why">{waitingForTurn}</span>
        <button
          type="button"
          className="workspace-unsent-action"
          onClick={() => dispatch(discardUnsent({ sessionId, messageId: message.id }))}
        >
          Remove
        </button>
      </div>
    )
  if (message.delivery?.state !== "failed") return null
  const { reason, diagnostic } = message.delivery
  const label = message.delivery.answerUnconfirmed
    ? answerUnconfirmed
    : unsentLabel(
        reason,
        diagnostic?.code,
        setupFailedFor(setups, message.id, answered),
        diagnostic?.message,
        ownerName,
      )
  const details =
    diagnostic?.code === "share_comment_only"
      ? commentOnlyShareSentence(ownerName)
      : (diagnostic?.message ?? failureCopy(reason))
  const report = diagnostic?.code ? `${diagnostic.code}\n${details}` : details
  const copyLabel = copied === "failed" ? "Copy failed; try again" : "Copy error details"
  return (
    <div className="workspace-unsent" role="status" data-unsent="">
      <span className="workspace-unsent-why">{label}</span>
      {offersModelKeys(diagnostic?.code, gatewayId, teams) ? (
        <button
          type="button"
          className="workspace-unsent-action"
          data-unsent-model-keys=""
          onClick={() => openSettings("organization")}
        >
          Add a key
        </button>
      ) : null}
      {resendable(message.delivery) ? (
        <button
          type="button"
          className="workspace-unsent-action"
          data-unsent-retry=""
          onClick={() => void retry(message.id)}
        >
          {diagnostic?.code !== "selection_changed"
            ? "Send again"
            : team || !message.delivery.model
              ? "Retry"
              : `Send on ${modelName(message.delivery.model, models)}`}
        </button>
      ) : null}
      <button
        type="button"
        className="workspace-unsent-action"
        data-unsent-dismiss=""
        onClick={() => dispatch(discardUnsent({ sessionId, messageId: message.id }))}
      >
        Dismiss
      </button>
      <span className="workspace-unsent-rule" aria-hidden="true" />
      <button
        type="button"
        className="workspace-unsent-action"
        data-unsent-copy=""
        data-copied={copied === "done" || undefined}
        aria-label={copyLabel}
        title={copyLabel}
        disabled={!write}
        onClick={async () => {
          if (!write) return
          try {
            await write(report)
            setCopied("done")
          } catch {
            setCopied("failed")
          }
        }}
      >
        <DesktopIcon name={copied === "done" ? "check" : "copy"} />
      </button>
    </div>
  )
}
