import { useRef } from "react"
import { QuotePill, type QuotedWords } from "../../../../conversation"
import { SpeakButton, useSpokenBox } from "../../../dictation"
import { DesktopIcon } from "../../../ui/icons"

export default function QuoteSelectionPill({ words }: { words: QuotedWords }) {
  const field = useRef<HTMLInputElement>(null)
  const spoken = useSpokenBox({
    name: "a comment",
    text: words.comment,
    onText: words.onCommentChange,
    field,
    isOpen: words.composing,
  })
  return (
    <QuotePill
      words={words}
      icon={<DesktopIcon name="comment" aria-hidden="true" />}
      spoken={spoken}
      composeRef={(compose) => {
        field.current = compose?.querySelector("input") ?? null
      }}
    >
      <SpeakButton spoken={spoken} />
    </QuotePill>
  )
}
