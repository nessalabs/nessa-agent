import { MiniView } from "@nessa-ui/react/mini-view"
import "./owner-ask-screening.css"
import { type OwnerAskShown, screeningLabel } from "../model/owner-ask"

export function OwnerAskScreening({
  ask,
}: {
  ask: Pick<OwnerAskShown, "askId" | "question">
}) {
  return (
    <MiniView
      label={ask.question}
      className="conversation-owner-ask"
      data-owner-ask={ask.askId}
      data-owner-ask-screening=""
    >
      <header className="conversation-owner-ask-head">
        <p className="conversation-owner-ask-question">{ask.question}</p>
        <p role="status" className="conversation-owner-ask-more nessa-text-4">
          {screeningLabel}
        </p>
      </header>
    </MiniView>
  )
}
