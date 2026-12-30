import { AccessQuestion, AccessRequestHost, type OwnerAskView } from "../../conversation"

export function PanelAccessAsk({
  chat,
  ask,
  agent,
  drawn,
  submit,
  raiseAccess,
  access,
  underway,
  revision,
  working,
  onEnd,
}: {
  chat: string
  ask: OwnerAskView | undefined
  agent: string
  drawn: boolean
  submit: (text: string) => Promise<boolean>
  raiseAccess: (mode: "auto" | "full") => Promise<"taken" | "changing" | "refused">
  access: "ask" | "auto" | "full" | undefined
  underway?: "ask" | "auto" | "full" | undefined
  revision?: string | undefined
  working: boolean
  onEnd: () => void
}) {
  return (
    <AccessRequestHost
      chat={chat}
      ask={ask}
      runsAt={access}
      underway={underway}
      working={working}
      revision={revision}
      raise={raiseAccess}
      approve="Allow"
      answer={(text) => submit(text).catch(() => false)}
      draw={(drawing) => (
        <AccessQuestion
          key={drawing.ask.askId}
          {...drawing}
          agent={agent}
          drawn={drawn}
          onEnd={onEnd}
        />
      )}
    />
  )
}
