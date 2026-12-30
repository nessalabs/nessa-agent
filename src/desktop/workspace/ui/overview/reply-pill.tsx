import { WorkspaceSendFailure } from "../send-failure"
import { useSendWaits } from "../use-send-waits"
import {
  createContext,
  useContext,
  useLayoutEffect,
  useRef,
  type MutableRefObject,
  type RefObject,
} from "react"
import { composerFieldAttribute } from "../../../model/composer-field"
import { SpeakButton, useSpokenReply } from "../../../dictation"
import { DesktopIcon } from "../../../ui/icons"
import { tooltip } from "../../../ui/tooltip"
import { sendMessage, setComposerText } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectComposerDraft, selectSending } from "../../adapters/store/selectors"
import { said } from "../../../ui/composer"
import { ComposerSpoken } from "../../../ui/composer-spoken"
import { useSecretStep } from "../../../secrets"
import { useUnsendable } from "../panes/composer-unsendable"
import { composing } from "../../../ui/composing"

export const ReplyCaret = createContext<MutableRefObject<string | null> | null>(null)

const pillLines = 4

export function sizeReplyPill(textarea: HTMLTextAreaElement, draft: string): void {
  if (draft === "") {
    textarea.style.height = ""
    return
  }
  textarea.style.height = "auto"
  const style = getComputedStyle(textarea)
  const line = Number.parseFloat(style.lineHeight) || 18
  const padding =
    Number.parseFloat(style.paddingTop) + Number.parseFloat(style.paddingBottom)
  textarea.style.height = `${Math.min(textarea.scrollHeight, line * pillLines + padding)}px`
}

export function ReplyPill({
  sessionId,
  agent,
  fieldRef,
  onLeave,
}: {
  sessionId: string
  agent: string
  fieldRef?: RefObject<HTMLTextAreaElement | null>
  onLeave: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const selection = useWorkspaceSelector((state) => selectComposerDraft(state, sessionId))
  const draft = selection?.text ?? ""
  const sending = useWorkspaceSelector((state) => selectSending(state, sessionId))
  const held = useSendWaits(sessionId)
  const own = useRef<HTMLTextAreaElement>(null)
  const field = fieldRef ?? own
  const caret = useContext(ReplyCaret)
  const spoken = useSpokenReply(sessionId, draft, field)

  useLayoutEffect(() => {
    const textarea = field.current
    if (textarea && caret?.current === sessionId && document.activeElement !== textarea)
      textarea.focus()
  }, [caret, sessionId, field])

  useLayoutEffect(() => {
    const textarea = field.current
    if (!textarea) return
    sizeReplyPill(textarea, spoken.shown)
  }, [spoken.shown, field])

  const unsendable = useUnsendable(selection, undefined, sessionId)

  const secrets = useSecretStep({
    sessionId,
    draft: selection,
    onSend: held
      ? undefined
      : (draft) =>
          void dispatch(
            sendMessage({ sessionId, initiator: "person", selection: { draft } }),
          ),
  })
  const waits = secrets.note ?? unsendable

  const send = () => {
    if (draft.trim() === "" || waits || spoken.isLive) return
    secrets.onSend?.()
  }

  return (
    <div className="agents-reply" data-reply-for={sessionId}>
      <WorkspaceSendFailure sessionId={sessionId} />
      <ComposerSpoken notes={[waits]} />
      {secrets.panel}
      <form
        className="desktop-composer agents-reply-pill"
        data-size="compact"
        data-sending={sending || undefined}
        onSubmit={(event) => {
          event.preventDefault()
          send()
        }}
      >
        <textarea
          ref={field}
          {...{ [composerFieldAttribute]: "" }}
          rows={1}
          aria-label={`Reply to ${agent}`}
          placeholder={`Reply to ${agent}…`}
          value={spoken.shown}
          readOnly={spoken.isLive}
          onChange={(event) =>
            dispatch(setComposerText({ sessionId, text: event.target.value }))
          }
          onFocus={() => {
            if (caret) caret.current = sessionId
          }}
          onKeyDown={(event) => {
            event.stopPropagation()
            if (spoken.onKeyDown(event)) return
            if (event.key === "Escape") {
              event.preventDefault()
              onLeave()
              return
            }
            if (event.key !== "Enter" || event.shiftKey || composing(event)) return
            event.preventDefault()
            send()
          }}
        />
        <SpeakButton spoken={spoken} className="agents-reply-speak" />
        <button
          type="submit"
          className="desktop-send agents-reply-send"
          aria-label="Send"
          disabled={held || spoken.isLive || draft.trim() === "" || waits !== undefined}
          {...said(waits)}
          {...tooltip(held ? "Chat isn’t connected yet" : (waits?.text ?? "Send"), {
            shortcut: held || waits ? undefined : "↩",
          })}
        >
          <DesktopIcon name="send" />
        </button>
      </form>
      {sending ? (
        <p className="agents-reply-note" role="status">
          Sending…
        </p>
      ) : null}
    </div>
  )
}
