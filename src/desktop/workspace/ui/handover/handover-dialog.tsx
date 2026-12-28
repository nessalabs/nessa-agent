import { useId, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { useKeyFirst, waitingForKey } from "../../../account-key/ui/key-first"
import type { HandoverDialog as Asked } from "../../application/workspace-state"
import { endHandover, handOff } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectHandover } from "../../adapters/store/selectors"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import { toldAs, usernameTyped } from "../../model/handover"
import { focusSessionRow } from "../row-focus"
import "./handover-dialog.css"

function focusHandoffs(): boolean {
  const title = document.querySelector<HTMLElement>("[data-handoffs-title]")
  title?.focus()
  return title !== null
}

interface Props {
  readonly sessionId: string
  readonly onClose: () => void
}

export default function HandoverDialog({
  dialog,
  onClose,
}: {
  dialog: Asked
  onClose: () => void
}) {
  const props = { sessionId: dialog.sessionId, onClose }
  return dialog.asks === "hand-off" ? <HandOff {...props} /> : <TakeBack {...props} />
}

function HandOff({ sessionId, onClose }: Props) {
  const dispatch = useWorkspaceDispatch()
  const [typed, setTyped] = useState("")
  const [isSending, setSending] = useState(false)
  const [stays, setStays] = useState<string | null>(null)
  const field = useRef<HTMLInputElement>(null)
  const form = useId()
  const line = useId()
  const username = usernameTyped(typed)
  const send = async () => {
    setSending(true)
    const why = await dispatch(handOff({ sessionId, username }))
    if (why === null) {
      onClose()
      return
    }
    setSending(false)
    setStays(toldAs(why, username))
    field.current?.focus()
  }
  const keyFirst = useKeyFirst(LOCAL_GATEWAY_ID, () => void send())
  const isBusy = keyFirst.isAsking || isSending
  const submit = () => {
    if (username === "" || isBusy) return
    setStays(null)
    keyFirst.start()
  }
  return (
    <Dialog
      open
      size="sm"
      title="Hand off this chat"
      showCloseButton={false}
      initialFocus={field}
      onReturnFocus={() => focusSessionRow(sessionId) || focusHandoffs()}
      onOpenChange={(open) => {
        if (!open && !isSending) onClose()
      }}
      data-handover-dialog="hand-off"
      footer={
        <>
          <Button variant="tinted" size="30" disabled={isSending} onClick={onClose}>
            Cancel
          </Button>
          <Button
            type="submit"
            form={form}
            variant="inverse"
            size="30"
            disabled={username === "" || isBusy}
          >
            {keyFirst.isAsking ? waitingForKey : "Hand Off"}
          </Button>
        </>
      }
    >
      <form
        id={form}
        onSubmit={(event) => {
          event.preventDefault()
          submit()
        }}
      >
        <Input
          ref={field}
          aria-label="Username"
          aria-describedby={line}
          aria-invalid={stays !== null || undefined}
          placeholder="Username"
          autoCapitalize="none"
          autoComplete="off"
          autoCorrect="off"
          spellCheck={false}
          readOnly={isBusy}
          value={typed}
          onChange={(event) => {
            setTyped(event.target.value)
            setStays(null)
          }}
        />
        <p id={line} className="handover-dialog-line" role={stays ? "alert" : undefined}>
          {stays ?? "The chat and its messages. Files stay here."}
        </p>
      </form>
      {keyFirst.step}
    </Dialog>
  )
}

function TakeBack({ sessionId, onClose }: Props) {
  const dispatch = useWorkspaceDispatch()
  const cancel = useRef<HTMLButtonElement>(null)
  const handover = useWorkspaceSelector((state) => selectHandover(state, sessionId))
  if (!handover) return null
  return (
    <Dialog
      open
      size="sm"
      title="Take this chat back?"
      description={`What ${handover.username} wrote is left out.`}
      showCloseButton={false}
      initialFocus={cancel}
      onReturnFocus={() => focusSessionRow(sessionId) || focusHandoffs()}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      data-handover-dialog="take-back"
      footer={
        <>
          <Button ref={cancel} variant="tinted" size="30" onClick={onClose}>
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            data-take-back=""
            onClick={() => {
              onClose()
              void dispatch(endHandover({ sessionId, wish: "take_back" }))
            }}
          >
            Take Back
          </Button>
        </>
      }
    />
  )
}
