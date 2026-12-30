import * as React from "react"
import {
  isScreeningAsk,
  OwnerAskCard,
  OwnerAskScreening,
  questionGone,
  type AnswerOutcome,
  type OwnerAskView,
} from "../../conversation"

export function PanelOwnerAsk({
  ask,
  submit,
}: {
  ask: OwnerAskView | undefined
  submit: (askId: string, text: string) => Promise<AnswerOutcome>
}) {
  const [press, setPress] = React.useState<{
    askId: string
    label: string
    outcome: AnswerOutcome | "sending"
  } | null>(null)
  const pressed = press && press.askId === ask?.askId ? press : null
  return (
    <>
      {ask && !ask.access && isScreeningAsk(ask) ? <OwnerAskScreening ask={ask} /> : null}
      {ask && !ask.access && !isScreeningAsk(ask) ? (
        <OwnerAskCard
          ask={ask}
          sending={
            pressed?.outcome === "sending" || pressed?.outcome === "sent"
              ? pressed.label
              : null
          }
          failure={
            pressed?.outcome === "gone"
              ? questionGone
              : pressed?.outcome === "failed"
                ? "This choice was not sent. Pick it again, or write your answer."
                : null
          }
          onChoose={(label) => {
            const { askId } = ask
            const settled = (outcome: AnswerOutcome) =>
              setPress((now) => (now?.askId === askId ? { askId, label, outcome } : now))
            setPress({ askId, label, outcome: "sending" })
            submit(askId, label).then(settled, () => settled("failed"))
          }}
        />
      ) : null}
    </>
  )
}
