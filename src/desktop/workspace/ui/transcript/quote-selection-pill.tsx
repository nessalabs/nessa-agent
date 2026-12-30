import { useRef, type ComponentType } from "react"
import type { QuotedWords, QuotePillProps } from "../../../../conversation"
import { SpeakButton, useSpokenBox } from "../../../dictation"
import { DesktopIcon } from "../../../ui/icons"

export default function QuoteSelectionPill({
  words,
  Pill,
}: {
  words: QuotedWords
  Pill: ComponentType<QuotePillProps>
}) {
  const field = useRef<HTMLInputElement>(null)
  const spoken = useSpokenBox({
    name: "a comment",
    text: words.comment,
    onText: words.onCommentChange,
    field,
    isOpen: words.composing,
  })
  return (
    <Pill
      words={words}
      icon={<DesktopIcon name="comment" aria-hidden="true" />}
      spoken={spoken}
      composeRef={(compose) => {
        field.current = compose?.querySelector("input") ?? null
      }}
    >
      <SpeakButton spoken={spoken} />
    </Pill>
  )
}
