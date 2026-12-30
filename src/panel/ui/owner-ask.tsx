import * as React from "react"
import {
  AccessRequestHost,
  isScreeningAsk,
  OwnerAskCard,
  OwnerAskScreening,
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
  submit: (askId: string, text: string) => Promise<boolean>
  raiseAccess: (mode: "auto" | "full") => Promise<"taken" | "changing" | "refused">
  access: "ask" | "auto" | "full" | undefined
  underway?: "ask" | "auto" | "full" | undefined
  revision?: string | undefined
  working: boolean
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
      <AccessRequestHost
        chat={chat}
        ask={ask}
        runsAt={access}
        underway={underway}
        working={working}
        revision={revision}
        raise={raiseAccess}
        answer={(asked, text) => submit(asked, text).catch(() => false)}
      />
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
            submit(ask.askId, label).then((taken) => taken || failed(), failed)
          }}
        />
      ) : null}
    </>
  )
}
