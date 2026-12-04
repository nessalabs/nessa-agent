import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { composing } from "../../ui/composing"
import { DesktopIcon } from "../../ui/icons"
import "./shares.css"

/**
 * What the person a chat or an issue is shared with writes in: a comment, or
 * (Can use) a message to the chat's agent. Nothing to pick here: the model,
 * access and voice are the owner's. ↵ or Send sends, never an Enter that
 * confirms an input method's text; the field clears only
 * once the gateway took it, and a refusal leaves the words where they were.
 */
export function ShareeComposer({
  placeholder,
  hint,
  onSend,
}: {
  placeholder: string
  hint: string
  onSend: (text: string) => Promise<void>
}) {
  const [text, setText] = useState("")
  const [sending, setSending] = useState(false)
  const send = () => {
    const body = text.trim()
    if (body === "" || sending) return
    setSending(true)
    onSend(body).then(
      () => {
        setText("")
        setSending(false)
      },
      () => setSending(false),
    )
  }
  return (
    <form
      className="shared-comment"
      data-sharee-composer
      onSubmit={(event) => {
        event.preventDefault()
        send()
      }}
    >
      <textarea
        className="shared-comment-field"
        aria-label={placeholder.replace("…", "")}
        placeholder={placeholder}
        rows={2}
        value={text}
        disabled={sending}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (composing(event)) return
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault()
            send()
          }
        }}
      />
      <div className="shared-comment-foot">
        <span className="shared-hint" role="status">
          {hint}
        </span>
        <Button
          type="submit"
          variant="inverse"
          size="icon-sm"
          aria-label="Send"
          disabled={sending || text.trim() === ""}
        >
          <DesktopIcon name="send" />
        </Button>
      </div>
    </form>
  )
}
