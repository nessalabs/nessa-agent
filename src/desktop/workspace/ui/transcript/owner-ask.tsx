import { Button } from "@nessa-ui/react/button"
import { AccessRequestHost, type AnswerOutcome } from "../../../../conversation"
import { chooseAccess, sendMessage } from "../../adapters/store/commands"
import { modelChanging } from "../../adapters/store/model-commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectAtWork, selectSession } from "../../adapters/store/selectors"
import type { OwnerAsk as Ask } from "../../model/workspace-index"
import { isScreeningAsk, screeningLabel } from "../../model/waiting-decisions"
import { openDecisions } from "../decisions/decisions-opening"
import "./owner-ask.css"
import { AutoPickLine } from "../chrome/auto-pick"
import { entry } from "../../application/workspace-state"

export function OwnerAsk({
  sessionId,
  onBox = false,
}: {
  sessionId: string
  onBox?: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  const ask = useWorkspaceSelector((state) => selectSession(state, sessionId)?.ask)
  const working = useWorkspaceSelector((state) => selectAtWork(state, sessionId))
  const runsAt = useWorkspaceSelector((state) => {
    if (
      modelChanging(state.workspace, sessionId) ||
      entry(state.workspace.transcripts, sessionId)?.modelControl?.pending
    )
      return undefined
    const access = entry(state.workspace.transcripts, sessionId)?.access
    return access && access.changing === undefined ? access.mode : undefined
  })
  const underway = useWorkspaceSelector((state) => {
    const choice = entry(state.workspace.accessChoices, sessionId)
    if (choice?.state === "changing") return choice.next ?? choice.mode
    if (choice?.state === "pending") return choice.mode
    return entry(state.workspace.transcripts, sessionId)?.access?.changing
  })
  const revision = useWorkspaceSelector(
    (state) => entry(state.workspace.transcripts, sessionId)?.revision,
  )
  const answer = (askId: string, text: string) =>
    dispatch(
      sendMessage({ sessionId, text, expectedAskId: askId, initiator: "person" }),
    ).then((outcome): AnswerOutcome =>
      outcome === "sent" ? "sent" : outcome === "stale" ? "gone" : "failed",
    )
  return (
    <>
      <AccessRequestHost
        chat={sessionId}
        ask={ask}
        runsAt={runsAt}
        underway={underway}
        working={working}
        revision={revision}
        raise={(mode) =>
          dispatch(chooseAccess({ sessionId, mode, initiator: "person" })).then(
            (outcome) =>
              outcome === "queued"
                ? "taken"
                : outcome === "taken" || outcome === "pending"
                  ? outcome
                  : "refused",
          )
        }
        answer={answer}
      />
      {ask && !ask.access && (!onBox || isScreeningAsk(ask)) ? (
        <DecisionPointer sessionId={sessionId} ask={ask} />
      ) : null}
    </>
  )
}

function DecisionPointer({ sessionId, ask }: { sessionId: string; ask: Ask }) {
  const screening = isScreeningAsk(ask)
  return (
    <div
      className="decision-chat-pill-dock"
      data-owner-ask={ask.askId}
      data-owner-ask-screening={screening ? "" : undefined}
    >
      <div className="decision-chat-pill">
        {screening ? (
          <>
            <span className="decision-chat-pill-question" title={ask.question}>
              {ask.question}
            </span>
            <span className="decision-chat-pill-screening" role="status">
              {screeningLabel}
            </span>
          </>
        ) : (
          <>
            <button
              type="button"
              className="decision-chat-pill-question"
              title={ask.question}
              onClick={() => openDecisions({ sessionId, askId: ask.askId, from: "chat" })}
            >
              {ask.question}
            </button>
            <Button
              size="28"
              className="decision-chat-pill-decide"
              data-owner-ask-decide=""
              onClick={() => openDecisions({ sessionId, askId: ask.askId, from: "chat" })}
            >
              Decide
            </Button>
          </>
        )}
      </div>
      {screening ? null : <AutoPickLine sessionId={sessionId} askId={ask.askId} />}
    </div>
  )
}
