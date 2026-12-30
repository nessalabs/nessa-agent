import { useRef, useState, type KeyboardEvent } from "react"
import { MiniViewAction } from "@nessa-ui/react/mini-view"

import { LONGEST_REPLY, type CardReply as Reply } from "../application/card-page"

const SHOW_ME = "Show me"

const isComposing = ({ nativeEvent }: KeyboardEvent) =>
  nativeEvent.isComposing || nativeEvent.keyCode === 229

export function CardReply({
  reply: { isTried, phase, isFailed },
  holdKeys,
  onTakeKeys,
  onReply,
  onClose,
}: {
  reply: Reply
  holdKeys: string
  onTakeKeys: () => Promise<boolean>
  onReply: (words: string) => void
  onClose: () => void
}) {
  const field = useRef<HTMLTextAreaElement>(null)
  const [words, setWords] = useState("")
  const isOpen = phase === "open"
  const canCheck = isOpen && words.trim() !== ""

  return (
    <div className="screen-card-reply">
      <textarea
        ref={field}
        aria-label="Your answer"
        placeholder="In your own words"
        className="nessa-text-5"
        maxLength={LONGEST_REPLY}
        readOnly={!isOpen}
        value={words}
        onChange={(event) => setWords(event.target.value)}
        onPointerDown={(event) => {
          if (phase === "waiting") event.preventDefault()
          if (isOpen) void onTakeKeys().then((has) => has && field.current?.focus())
        }}
        onKeyDown={(event) => {
          if (isComposing(event)) return
          if (event.key === "Escape") onClose()
          if (event.key !== "Enter" || event.shiftKey) return
          event.preventDefault()
          if (canCheck) onReply(words)
        }}
      />
      {isFailed ? (
        <p role="status" className="screen-card-quiet nessa-text-4">
          That didn’t go through. Try again.
        </p>
      ) : null}
      <div className="screen-card-reply-row">
        <p className="screen-card-quiet nessa-text-4">
          {holdKeys ? `Hold ${holdKeys} to say it` : null}
        </p>
        {isTried ? (
          <MiniViewAction
            size="small"
            emphasis="quiet"
            disabled={!isOpen}
            onClick={() => onReply(SHOW_ME)}
          >
            {SHOW_ME}
          </MiniViewAction>
        ) : null}
        <MiniViewAction
          size="small"
          emphasis="main"
          disabled={!canCheck}
          onClick={() => onReply(words)}
        >
          Check
        </MiniViewAction>
      </div>
    </div>
  )
}
