import { questionTargets, type QuestionTarget } from "@nessa/client/internal"
import { useState } from "react"
import { questionAnswerReady, questionChoices, type Conversation } from "../model"
import { controlConversation, refollowConversation } from "../adapters/store/slice"
import { useConversationDispatch } from "../adapters/store/hooks"

import {
  Questionnaire,
  QuestionnaireActions,
  QuestionnaireChoice,
  QuestionnaireChoices,
  QuestionnaireDescription,
  QuestionnaireHeader,
  QuestionnaireInput,
  QuestionnaireItem,
  QuestionnaireSubmit,
  QuestionnaireTitle,
} from "@nessa-ui/react/questionnaire"
import { Button } from "@nessa-ui/react/button"

type Asked = QuestionTarget

export function ConversationQuestions({
  conversation,
  gatewayAvailable,
}: {
  conversation: Conversation
  gatewayAvailable: boolean
}) {
  const questions =
    conversation.serverConversationId && conversation.remote
      ? questionTargets({
          sessionId: conversation.serverConversationId,
          questions: conversation.remote.questions,
        })
      : []
  const waiting = conversation.remote?.questionsWaiting ?? []
  if (!questions.length && !waiting.length) return null
  return (
    <div className="flex flex-col gap-3">
      {waiting.map((one) => (
        <WaitingQuestion
          key={one.questionSetId}
          waiting={one}
          conversation={conversation}
          gatewayAvailable={gatewayAvailable}
        />
      ))}
      {questions.map((ask) => (
        <ConversationQuestion
          key={JSON.stringify([
            ask.sessionId,
            ask.questionSetId,
            ask.turnId,
            ask.questionId,
          ])}
          ask={ask}
          conversation={conversation}
          gatewayAvailable={gatewayAvailable}
        />
      ))}
    </div>
  )
}

function WaitingQuestion({
  waiting,
  conversation,
  gatewayAvailable,
}: {
  waiting: { questionSetId: string; message: string; failed: boolean }
  conversation: Conversation
  gatewayAvailable: boolean
}) {
  const dispatch = useConversationDispatch()
  return (
    <Questionnaire
      aria-label={waiting.message}
      aria-busy={!waiting.failed}
      className="max-w-[85%] self-start"
    >
      <QuestionnaireHeader>
        <QuestionnaireTitle>{waiting.message}</QuestionnaireTitle>
        <QuestionnaireDescription role="status">
          {waiting.failed
            ? "This question could not be loaded. Trying again…"
            : "Loading this question before you can answer…"}
        </QuestionnaireDescription>
      </QuestionnaireHeader>
      {waiting.failed ? (
        <QuestionnaireActions>
          <Button
            variant="ghost"
            disabled={!gatewayAvailable}
            onClick={() => void dispatch(refollowConversation(conversation.id))}
          >
            Try again
          </Button>
        </QuestionnaireActions>
      ) : null}
    </Questionnaire>
  )
}

function ConversationQuestion({
  ask,
  conversation,
  gatewayAvailable,
}: {
  ask: Asked
  conversation: Conversation
  gatewayAvailable: boolean
}) {
  const dispatch = useConversationDispatch()
  const [chosen, setChosen] = useState<ReadonlyMap<string, string[]>>(new Map())
  const [ownWords, setOwnWords] = useState<ReadonlyMap<string, string>>(new Map())
  const busy = !gatewayAvailable || conversation.controlPending
  const answered = questionAnswerReady(ask.questions, chosen, ownWords)

  const send = (
    choices: { key: string; values: string[]; ownWords?: string }[] | null,
  ) => {
    void dispatch(
      controlConversation({
        id: conversation.id,
        control: {
          kind: "answerQuestion",
          target: ask,
          choices,
        },
      }),
    )
  }

  return (
    <Questionnaire
      aria-label={ask.message}
      aria-busy={conversation.controlPending}
      className="max-w-[85%] self-start"
    >
      <QuestionnaireHeader>
        <QuestionnaireTitle>{ask.message}</QuestionnaireTitle>
      </QuestionnaireHeader>
      {ask.questions.map((question) => (
        <QuestionnaireItem key={question.key}>
          {ask.questions.length > 1 || question.header ? (
            <QuestionnaireTitle>{question.header ?? question.prompt}</QuestionnaireTitle>
          ) : null}
          {ask.questions.length > 1 && question.header ? (
            <QuestionnaireDescription>{question.prompt}</QuestionnaireDescription>
          ) : null}
          {ask.questions.length > 1 && question.required ? (
            <QuestionnaireDescription>Choose an answer</QuestionnaireDescription>
          ) : null}
          <QuestionnaireChoices
            aria-required={question.required}
            multiple={question.multiSelect}
            value={chosen.get(question.key) ?? []}
            onValueChange={(value) =>
              setChosen((current) => new Map(current).set(question.key, value))
            }
          >
            {question.options.map((option) => (
              <QuestionnaireChoice
                key={option.value}
                value={option.value}
                disabled={busy}
              >
                {option.label}
                {option.description ? (
                  <QuestionnaireDescription>
                    {option.description}
                  </QuestionnaireDescription>
                ) : null}
              </QuestionnaireChoice>
            ))}
          </QuestionnaireChoices>
          {question.freeText ? (
            <QuestionnaireInput
              name={`${question.key}_custom`}
              aria-label={`Your own answer to: ${question.prompt}`}
              placeholder="Or answer in your own words"
              disabled={busy}
              value={ownWords.get(question.key) ?? ""}
              onChange={(event) =>
                setOwnWords((current) =>
                  new Map(current).set(question.key, event.target.value),
                )
              }
            />
          ) : null}
        </QuestionnaireItem>
      ))}
      <QuestionnaireActions>
        <Button
          variant="ghost"
          disabled={busy}
          onClick={() => {
            send(null)
          }}
        >
          Skip
        </Button>
        <QuestionnaireSubmit
          disabled={busy || !answered}
          onClick={() => {
            send(questionChoices(ask.questions, chosen, ownWords))
          }}
        >
          Answer
        </QuestionnaireSubmit>
      </QuestionnaireActions>
    </Questionnaire>
  )
}
