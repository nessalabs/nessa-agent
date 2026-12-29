import * as React from "react"
import {
  isScreeningAsk,
  OwnerAskCard,
  OwnerAskScreening,
  type OwnerAskView,
} from "../../conversation"

export function PanelOwnerAsk({
  ask,
  submit,
}: {
  ask: OwnerAskView | undefined
  submit: (text: string) => Promise<boolean>
}) {
  const [sending, setSending] = React.useState<{ askId: string; label: string } | null>(
    null,
  )
  const [failure, setFailure] = React.useState<string | null>(null)
  const askId = ask?.askId
  React.useEffect(() => {
    setSending(null)
    setFailure(null)
  }, [askId])
  return (
    <>
      {ask && !ask.access && isScreeningAsk(ask) ? <OwnerAskScreening ask={ask} /> : null}
      {ask && !ask.access && !isScreeningAsk(ask) ? (
        <OwnerAskCard
          ask={ask}
          sending={sending?.askId === ask.askId ? sending.label : null}
          failure={failure}
          onChoose={(label) => {
            setSending({ askId: ask.askId, label })
            setFailure(null)
            const failed = () => {
              setSending(null)
              setFailure("This choice was not sent. Pick it again, or write your answer.")
            }
            submit(label).then((taken) => taken || failed(), failed)
          }}
        />
      ) : null}
    </>
  )
}
