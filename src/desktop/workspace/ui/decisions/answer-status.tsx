import type { WaitingDecision } from "../../model/waiting-decisions"
import { entryOf } from "../../model/decisions-viewer"
import { waitingForTurn } from "../failure-copy"
import { failureWords, useDecisionAnswers, useWaitingAnswer } from "./decision-answers"
import "./answer-status.css"

export function AnswerStatus({ decision }: { decision: WaitingDecision }) {
  const { viewer } = useDecisionAnswers()
  const failure = entryOf(viewer.failures, decision.item)
  if (useWaitingAnswer(decision))
    return (
      <span role="status" className="decisions-view-waiting" data-decisions-waiting="">
        {waitingForTurn}
      </span>
    )
  return failure && failure !== "sent" ? (
    <span role="status" className="decisions-view-failure" data-decisions-failure="">
      {failureWords[failure]}
    </span>
  ) : null
}
