import * as React from "react"
import {
  AccessRequestHost,
  isScreeningAsk,
  OwnerAskCard,
  OwnerAskScreening,
  questionGone,
  type AnswerOutcome,
  type OwnerAskView,
} from "../../conversation"

export function PanelOwnerAsk({
  chat,
  ask,
  submit,
  raiseAccess,
  access,
  underway,
  revision,
  working,
}: {
  chat: string
  ask: OwnerAskView | undefined
  submit: (askId: string, text: string) => Promise<AnswerOutcome>
  raiseAccess: (mode: "auto" | "full") => Promise<"taken" | "changing" | "refused">
  access: "ask" | "auto" | "full" | undefined
  underway?: "ask" | "auto" | "full" | undefined
  revision?: string | undefined
  working: boolean
}) {
  const [press, setPress] = React.useState<{
    askId: string
    label: string
    outcome: AnswerOutcome | "sending"
  } | null>(null)
  const pressed = press && press.askId === ask?.askId ? press : null
  return (
    <>
      <AccessRequestHost
        chat={chat}
        ask={ask}
        runsAt={access}
        underway={underway}
        working={working}
        revision={revision}
        raise={raiseAccess}
        answer={submit}
      />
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
