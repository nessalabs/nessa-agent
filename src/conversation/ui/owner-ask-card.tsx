import { Badge } from "@nessa-ui/react/badge"
import {
  Questionnaire,
  QuestionnaireChoice,
  QuestionnaireChoices,
  QuestionnaireDescription,
  QuestionnaireHeader,
  QuestionnaireItem,
  QuestionnaireTitle,
} from "@nessa-ui/react/questionnaire"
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
    <Questionnaire
      aria-label={ask.question}
      className="conversation-owner-ask"
      data-owner-ask={ask.askId}
      data-owner-ask-screening=""
    >
      <QuestionnaireHeader>
        <QuestionnaireTitle>{ask.question}</QuestionnaireTitle>
        <QuestionnaireDescription role="status">
          {screeningLabel}
        </QuestionnaireDescription>
      </QuestionnaireHeader>
    </Questionnaire>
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
  const recommended = ask.choices[ask.recommended]
  const undo = undoDiffers(ask)
  return (
    <Questionnaire
      aria-label={ask.question}
      aria-busy={sending !== null}
      className="conversation-owner-ask"
      data-owner-ask={ask.askId}
    >
      <QuestionnaireHeader>
        <div className="conversation-owner-ask-question">
          <QuestionnaireTitle>{ask.question}</QuestionnaireTitle>
          {ask.summary ? (
            <QuestionnaireDescription data-owner-ask-summary>
              {ask.summary}
            </QuestionnaireDescription>
          ) : null}
        </div>
        {recommended ? (
          <QuestionnaireDescription data-owner-ask-reason>
            Recommended: {recommended.label}. {ask.reason}
          </QuestionnaireDescription>
        ) : null}
      </QuestionnaireHeader>
      <QuestionnaireItem name={`ask-${ask.askId}`}>
        <QuestionnaireChoices
          value={sending === null ? [] : [sending]}
          onValueChange={(value) => {
            const label = value[0]
            if (label !== undefined && sending === null) onChoose(label)
          }}
        >
          {ask.choices.map((choice, index) => (
            <QuestionnaireChoice
              key={choice.label}
              value={choice.label}
              disabled={sending !== null || choice.picks !== undefined}
              data-owner-ask-choice={choice.label}
            >
              <span className="conversation-owner-ask-label">
                {choice.label}
                {index === ask.recommended ? (
                  <Badge variant="secondary" data-owner-ask-recommended>
                    Recommended
                  </Badge>
                ) : null}
                {undo && choice.undo ? (
                  <Badge variant="outline" data-owner-ask-undo={choice.undo}>
                    {undoLabels[choice.undo]}
                  </Badge>
                ) : null}
              </span>
              <QuestionnaireDescription>
                {choice.consequence}
                {choice.picks
                  ? " Pick it in Nessa's window, or write the folder's path below."
                  : null}
              </QuestionnaireDescription>
            </QuestionnaireChoice>
          ))}
        </QuestionnaireChoices>
      </QuestionnaireItem>
      {aside}
      {failure ? (
        <QuestionnaireDescription role="status" data-owner-ask-failure>
          {failure}
        </QuestionnaireDescription>
      ) : (
        <QuestionnaireDescription>
          Tap a choice to answer, or write your own reply.
        </QuestionnaireDescription>
      )}
    </Questionnaire>
  )
}
