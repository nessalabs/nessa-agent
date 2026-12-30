import { MiniView } from "@nessa-ui/react/mini-view"
import type { ReactNode } from "react"
import "./owner-ask-card.css"
import {
  type OwnerAskShown,
  screeningLabel,
  undoDiffers,
  undoLabels,
} from "../model/owner-ask"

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

export function OwnerAskCard({
  ask,
  sending,
  failure,
  onChoose,
  aside,
}: {
  ask: Omit<OwnerAskShown, "access">
  sending: string | null
  failure: string | null
  onChoose: (label: string) => void
  aside?: ReactNode
}) {
  const undo = undoDiffers(ask)
  return (
    <MiniView
      label={ask.question}
      tone="blue"
      aria-busy={sending !== null}
      className="conversation-owner-ask"
      data-owner-ask={ask.askId}
    >
      <header className="conversation-owner-ask-head">
        <p className="conversation-owner-ask-question">{ask.question}</p>
        {ask.summary ? (
          <p className="conversation-owner-ask-more nessa-text-4" data-owner-ask-summary>
            {ask.summary}
          </p>
        ) : null}
      </header>
      <div className="conversation-owner-ask-choices">
        {ask.choices.map((choice, index) => (
          <button
            key={choice.label}
            type="button"
            className="conversation-owner-ask-choice"
            disabled={sending !== null || choice.picks !== undefined}
            data-owner-ask-choice={choice.label}
            data-chosen={sending === choice.label ? "" : undefined}
            onClick={() => onChoose(choice.label)}
          >
            <span className="conversation-owner-ask-label">
              {choice.label}
              {index === ask.recommended ? (
                <span
                  className="conversation-owner-ask-mark nessa-text-3"
                  data-owner-ask-recommended
                >
                  Recommended
                </span>
              ) : null}
            </span>
            <span className="conversation-owner-ask-more nessa-text-4">
              {choice.consequence}
              {choice.picks
                ? " Pick it in Nessa's window, or write the folder's path below."
                : null}
            </span>
            {index === ask.recommended && ask.reason ? (
              <span
                className="conversation-owner-ask-more nessa-text-4"
                data-owner-ask-reason
              >
                {ask.reason}
              </span>
            ) : null}
            {undo && choice.undo ? (
              <span
                className="conversation-owner-ask-more nessa-text-4"
                data-owner-ask-undo={choice.undo}
              >
                {undoLabels[choice.undo]}
              </span>
            ) : null}
          </button>
        ))}
      </div>
      {aside}
      <p role="status" className="sr-only" data-owner-ask-sending>
        {sending === null ? "" : `Sending ${sending}`}
      </p>
      {failure ? (
        <p
          role="status"
          className="conversation-owner-ask-more nessa-text-4"
          data-owner-ask-failure
        >
          {failure}
        </p>
      ) : null}
    </MiniView>
  )
}
