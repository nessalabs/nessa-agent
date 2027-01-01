import { type OwnerAskShown, screeningLabel } from "../model/owner-ask"
import "./question-dock.css"

export function OwnerAskScreening({
  ask,
}: {
  ask: Pick<OwnerAskShown, "askId" | "question">
}) {
  return (
    <div
      role="group"
      aria-label={ask.question}
      className="question-dock"
      data-owner-ask={ask.askId}
      data-owner-ask-screening=""
    >
      <div className="question-dock-head">
        <p className="question-dock-title">{ask.question}</p>
      </div>
      <p role="status" className="question-dock-detail">
        {screeningLabel}
      </p>
    </div>
  )
}
