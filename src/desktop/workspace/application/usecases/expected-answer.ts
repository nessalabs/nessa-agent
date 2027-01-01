import { askedDecision, expectedAnswer, textContent } from "../../../../conversation"
import { messageText, type TurnMessage } from "../../model/transcript"
import { entry, sessionOf, type WorkspaceState } from "../workspace-state"

export function withExpectedAnswer(
  state: WorkspaceState,
  sessionId: string,
  message: TurnMessage,
): TurnMessage {
  const { answered: _, sentWhileAsked: _asked, ...row } = message
  const ask = sessionOf(state, sessionId)?.ask
  if (
    !ask ||
    row.returnsAsk ||
    row.press ||
    row.followUpOf !== undefined ||
    (row.expectedAskId ?? ask.askId) !== ask.askId
  )
    return row
  const isAnswered = [
    ...(entry(state.outbox, sessionId) ?? []),
    ...(entry(state.transcripts, sessionId)?.messages ?? []),
  ].some(
    (each) =>
      each.role === "user" &&
      each.id !== row.id &&
      (each.sentWhileAsked ?? each.answered?.askId) === ask.askId &&
      each.delivery?.state !== "failed",
  )
  const answered = isAnswered
    ? undefined
    : expectedAnswer(askedDecision(ask), textContent(messageText(row)), [])
  return { ...row, sentWhileAsked: ask.askId, ...(answered ? { answered } : {}) }
}
