import * as React from "react"
import {
  isScreeningAsk,
  optionNamed,
  contentText,
  OwnerAskScreening,
  ownerQuestion,
  questionGone,
  type AnswerOutcome,
  type MessageContent,
  type OwnerAskView,
} from "../../conversation"
import { useSettling, type QuestionAsks } from "../../conversation/ask"

const FOLDER_HINT = "Pick it in Nessa's window, or write the folder's path below."
const NOT_SENT = "This choice was not sent. Pick it again, or write your answer."

interface Press {
  readonly label: string
  readonly outcome: AnswerOutcome | "sending"
}

export function PanelOwnerScreening({ ask }: { ask: OwnerAskView | undefined }) {
  return ask && !ask.access && isScreeningAsk(ask) ? (
    <OwnerAskScreening ask={ask} />
  ) : null
}

export type OwnerAnswer = (askId: string, label: string) => Promise<AnswerOutcome>

export function inFront(agent: QuestionAsks, decision: QuestionAsks): QuestionAsks {
  return agent.front || agent.loading ? agent : decision
}

export function useOwnerQuestion(
  ask: OwnerAskView | undefined,
  submit: OwnerAnswer,
  { gatewayAvailable, drawn }: { gatewayAvailable: boolean; drawn: boolean },
): QuestionAsks {
  const shown = ask && !ask.access && !isScreeningAsk(ask) ? ask : undefined
  const [settled, setSettled] = React.useState<string>()
  useSettling(drawn ? shown?.askId : undefined, setSettled, () => setSettled(undefined))
  const [presses, setPresses] = React.useState<ReadonlyMap<string, Press>>(new Map())
  const pressed = shown && presses.get(shown.askId)
  const pending = pressed?.outcome === "sending" || pressed?.outcome === "sent"
  const ready =
    shown !== undefined &&
    settled === shown.askId &&
    drawn &&
    gatewayAvailable &&
    !pending
  const front = shown && ownerQuestion(shown, FOLDER_HINT)
  const field = front?.questions[0]

  const pick = (label: string) => {
    const choice = shown?.choices.find((each) => each.label === label)
    if (!ready || !shown || !choice || choice.picks) return
    const { askId } = shown
    const became = (outcome: Press["outcome"]) =>
      setPresses((now) => new Map(now).set(askId, { label, outcome }))
    became("sending")
    submit(askId, label).then(became, () => became("failed"))
  }
  const alone = (content: MessageContent) =>
    content.every(({ type }) => type === "text" || type === "pasted-text")
  const named = (content: MessageContent) =>
    drawn && alone(content)
      ? optionNamed(field?.options ?? [], contentText(content))?.value
      : undefined

  return {
    front,
    field,
    deck: {
      at: 0,
      step: "next",
      given: new Map(
        pending && shown ? [[shown.askId, { values: [pressed.label] }]] : [],
      ),
    },
    done: false,
    pending,
    ready,
    skips: false,
    ...(shown && shown.recommended !== undefined
      ? { recommended: shown.choices[shown.recommended]?.label }
      : {}),
    ...(pressed?.outcome === "gone"
      ? { failure: questionGone }
      : pressed?.outcome === "failed"
        ? { failure: NOT_SENT }
        : {}),
    turn: (event) => {
      if (event.kind === "pick") pick(event.value)
      else if (event.kind === "enter" && event.focused !== undefined) pick(event.focused)
    },
    editWords: () => {},
    takesWords: (content) => drawn && field !== undefined && alone(content),
    named,
    say: (content, taken) => {
      const label = named(content)
      if (label === undefined) return "message"
      if (!ready || shown?.choices.find((each) => each.label === label)?.picks)
        return "held"
      taken()
      pick(label)
      return "taken"
    },
    tryAgain: () => {},
  }
}
