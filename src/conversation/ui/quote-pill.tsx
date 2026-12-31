import type { CSSProperties, ReactNode, Ref } from "react"
import {
  SelectionTooltip,
  SelectionTooltipCompose,
  SelectionTooltipComposeTrigger,
  SelectionTooltipLabel,
  SelectionTooltipPanel,
} from "@nessa-ui/react/selection-tooltip"
import { QUOTED_SELECTION_LIMITS } from "../model"
import type { QuotedWords } from "./use-quoted-words"
import "./quote-pill.css"

export interface QuotePillProps {
  words: QuotedWords
  icon: ReactNode
  spoken?: { readonly shown: string; readonly isLive: boolean; readonly done: () => void }
  composeRef?: Ref<HTMLDivElement>
  children?: ReactNode
}

export default function QuotePill({
  words,
  icon,
  spoken,
  composeRef,
  children,
}: QuotePillProps) {
  const { place, composing, refused } = words
  const isLive = spoken?.isLive === true
  return (
    <SelectionTooltip
      className="nessa-quote-pill"
      data-quote-selection=""
      data-below={place.below || undefined}
      data-by-keyboard={words.byKeyboard || undefined}
      side={place.below ? "bottom" : "top"}
      style={
        {
          left: place.left,
          top: place.top,
          "--quote-lean": `${place.lean}px`,
        } as CSSProperties
      }
      aria-label="Selected words"
      composing={composing}
      onComposingChange={words.onComposingChange}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || composing) return
        event.preventDefault()
        words.onDismiss()
      }}
    >
      <SelectionTooltipComposeTrigger aria-label="Comment">
        {icon}
        <SelectionTooltipLabel>Comment</SelectionTooltipLabel>
      </SelectionTooltipComposeTrigger>
      <SelectionTooltipCompose
        aria-label="Comment on the selection"
        placeholder="Add a comment…"
        submitLabel="Add to message"
        ref={composeRef}
        value={spoken ? spoken.shown : words.comment}
        onValueChange={(typed) => {
          if (!isLive) words.onCommentChange(typed)
        }}
        data-speaking={isLive || undefined}
        onSubmit={(said) => (isLive ? spoken?.done() : words.onSubmit(said))}
      >
        {children}
      </SelectionTooltipCompose>
      {refused === "too-many" || refused === "too-long" ? (
        <SelectionTooltipPanel className="nessa-quote-pill-note" role="status">
          {refused === "too-many"
            ? `A message can carry ${QUOTED_SELECTION_LIMITS.quotes} quotes.`
            : "This message has no room for another quote."}
        </SelectionTooltipPanel>
      ) : null}
    </SelectionTooltip>
  )
}
