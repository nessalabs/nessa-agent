import { Button } from "@nessa-ui/react/button"
import {
  Questionnaire,
  QuestionnaireActions,
  QuestionnaireDescription,
  QuestionnaireHeader,
  QuestionnaireTitle,
} from "@nessa-ui/react/questionnaire"
import { retryReview } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectDecisionsShownFor, selectSession } from "../../adapters/store/selectors"
import { canDecline, entryOf, locked, pickWords } from "../../model/decisions-viewer"
import type { TranscriptQuestion } from "../../model/transcript"
import { questionPages } from "../../model/waiting-decisions"
import { agentName, agentOf } from "../../model/workspace-index"
import { failureWords, useDecisionAnswersIfAny } from "../decisions/decision-answers"
import { openDecisions } from "../decisions/decisions-opening"
import "./owner-ask.css"

export function QuestionCard({
  sessionId,
  question,
}: {
  sessionId: string
  question: TranscriptQuestion
}) {
  const dispatch = useWorkspaceDispatch()
  const answers = useDecisionAnswersIfAny()
  const model = useWorkspaceSelector((state) => selectSession(state, sessionId)?.model)
  const listed = useWorkspaceSelector((state) =>
    selectDecisionsShownFor(state, sessionId),
  )
  const key = question.key
  if (question.loading)
    return (
      <Questionnaire
        aria-label={question.message}
        aria-busy={question.loading === "reading"}
        className="workspace-question"
      >
        <QuestionnaireHeader>
          <QuestionnaireTitle>{question.message}</QuestionnaireTitle>
          <QuestionnaireDescription role="status">
            {question.loading === "failed"
              ? "This question could not be loaded. Trying again…"
              : "Loading this question before you can answer…"}
          </QuestionnaireDescription>
        </QuestionnaireHeader>
        {question.loading === "failed" && key ? (
          <QuestionnaireActions className="workspace-question-actions">
            <button
              type="button"
              className="workspace-button"
              onClick={() => void dispatch(retryReview({ sessionId, approvalId: key }))}
            >
              Try again
            </button>
          </QuestionnaireActions>
        ) : null}
      </Questionnaire>
    )

  const agent = model ? agentName(agentOf(model)) : "The agent"
  const pages = questionPages(question)
  const item = pages[0]?.key
  const queued = listed.filter(
    (each) => each.sessionId === sessionId && item !== undefined && each.item === item,
  )
  const viewer = answers?.viewer
  const decidedCount = viewer ? queued.filter((each) => locked(viewer, each)).length : 0
  const others = new Set(
    listed.filter((each) => each.sessionId !== sessionId).map((each) => each.item),
  ).size
  const going =
    viewer !== undefined &&
    item !== undefined &&
    entryOf(viewer.flights, sessionId) === item
  const failure =
    viewer && item !== undefined ? entryOf(viewer.failures, item) : undefined
  const skippable =
    answers !== null &&
    viewer !== undefined &&
    item !== undefined &&
    queued.length > 0 &&
    canDecline(viewer, listed, sessionId, item)
  const one = question.questions.length === 1
  const line = [
    one
      ? `${question.questions[0]?.options.length ?? 0} choices`
      : decidedCount
        ? `${decidedCount} of ${question.questions.length} answered`
        : undefined,
    others ? `${others} more waiting` : undefined,
  ]
    .filter(Boolean)
    .join(" · ")
  return (
    <Questionnaire
      aria-label={question.message}
      aria-busy={going}
      className="decision-pointer"
      data-question={question.questionId}
    >
      <QuestionnaireHeader>
        <div className="decision-pointer-head">
          <p className="decision-pointer-who">
            {one
              ? `${agent} is asking you`
              : `${agent} is asking you ${question.questions.length} questions`}
          </p>
          {one ? (
            <QuestionnaireTitle>{question.questions[0]?.prompt}</QuestionnaireTitle>
          ) : (
            <ol className="decision-pointer-list" data-question-list="">
              {question.questions.map((field, at) => {
                const page = queued[at]
                const lock =
                  page && viewer ? entryOf(viewer.locks, page.ask.askId) : undefined
                return (
                  <li key={field.key} data-answered={lock ? "" : undefined}>
                    <span className="decision-pointer-q">{field.prompt}</span>
                    {lock && page ? (
                      <span className="decision-pointer-a">
                        {pickWords(page, lock.draft)}
                      </span>
                    ) : null}
                  </li>
                )
              })}
            </ol>
          )}
          {line ? (
            <QuestionnaireDescription data-question-line="">
              {line}
            </QuestionnaireDescription>
          ) : null}
        </div>
      </QuestionnaireHeader>
      {failure && failure !== "sent" ? (
        <p className="workspace-question-failure" role="status">
          {failureWords[failure]}
        </p>
      ) : null}
      <QuestionnaireActions>
        <Button
          variant="secondary"
          disabled={!skippable || going}
          data-question-skip=""
          onClick={() => {
            const first = queued[0]
            if (first && answers) void answers.answer(first, true)
          }}
        >
          Skip
        </Button>
        <Button
          disabled={going}
          data-question-answer=""
          onClick={() =>
            openDecisions({ sessionId, ...(item === undefined ? {} : { askId: item }) })
          }
        >
          {decidedCount ? "Continue" : "Answer"}
        </Button>
      </QuestionnaireActions>
    </Questionnaire>
  )
}
