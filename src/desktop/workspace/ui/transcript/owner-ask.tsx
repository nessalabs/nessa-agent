import { Button } from "@nessa-ui/react/button"
import { AccessRequestHost } from "../../../../conversation"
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

/**
 * The decision an agent in this session asked the person, while the session's
 * list row says it is still asked. The chat only says it waits: Decide opens
 * Decisions on it, the one place the person decides, where the brief sits
 * beside the choices. Typing an answer here still answers it; either way the
 * gateway then says nothing is asked and the pointer leaves.
 *
 * An agent's request for more access is the red card, whose round is
 * `AccessRequestHost`'s, the same as the panel's: Approve raises the
 * session's access by the person's own access command, the same as the
 * composer's shield, and answers once the source's conversation says the
 * session runs at it, every fact here as its owner states it.
 */
export function OwnerAsk({ sessionId }: { sessionId: string }) {
  const dispatch = useWorkspaceDispatch()
  const ask = useWorkspaceSelector((state) => selectSession(state, sessionId)?.ask)
  const working = useWorkspaceSelector((state) => selectAtWork(state, sessionId))
  // Approve waits while the session's access or model is still changing, or
  // a model change is left unconfirmed: the chat runs at nothing settled
  // until then, and settling the change may move it to Ask. (A message does
  // not wait for an unconfirmed change: its send settles it.)
  const runsAt = useWorkspaceSelector((state) => {
    if (
      modelChanging(state.workspace, sessionId) ||
      entry(state.workspace.transcripts, sessionId)?.modelControl?.pending
    )
      return undefined
    const access = entry(state.workspace.transcripts, sessionId)?.access
    return access && access.changing === undefined ? access.mode : undefined
  })
  // Where a change on its way is headed: the source's own, or the person's
  // choice held for a turn's end or asked of the source. A taken choice is
  // not one: the source has it, and its conversation says where it landed.
  const underway = useWorkspaceSelector((state) => {
    const choice = entry(state.workspace.accessChoices, sessionId)
    if (choice?.state === "changing") return choice.next ?? choice.mode
    if (choice?.state === "pending") return choice.mode
    return entry(state.workspace.transcripts, sessionId)?.access?.changing
  })
  const revision = useWorkspaceSelector(
    (state) => entry(state.workspace.transcripts, sessionId)?.revision,
  )
  const answer = (text: string) =>
    dispatch(sendMessage({ sessionId, text, initiator: "person" })).then(
      (outcome) => outcome === "sent",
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
            // Queued behind a change on its way, it is asked once that
            // settles: for the card, a change on its way like any other
            // (`underway` names where it is headed).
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
      {ask && !ask.access ? <DecisionPointer sessionId={sessionId} ask={ask} /> : null}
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
