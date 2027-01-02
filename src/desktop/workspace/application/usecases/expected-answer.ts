import {
  askedDecision,
  expectedAnswer,
  textContent,
  type EarlierMessage,
} from "../../../../conversation"
import { messageText, type TurnMessage } from "../../model/transcript"
import { entry, sessionOf, type WorkspaceState } from "../workspace-state"

const earlierMessage = ({
  sentWhileAsked,
  answered,
  delivery,
}: TurnMessage): EarlierMessage => ({
  from: "user",
  sentWhileAsked,
  answered,
  receipt: delivery?.state === "failed" ? "failed" : "sending",
})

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
  const sentWhileAsked = askedDecision(ask)
  const earlier = [
    ...(entry(state.outbox, sessionId) ?? []),
    ...(entry(state.transcripts, sessionId)?.messages ?? []),
  ].flatMap((each) =>
    each.role === "user" && each.id !== row.id ? [earlierMessage(each)] : [],
  )
  const answered = expectedAnswer(sentWhileAsked, textContent(messageText(row)), earlier)
  return { ...row, sentWhileAsked, ...(answered ? { answered } : {}) }
}
