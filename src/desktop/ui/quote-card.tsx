import { useCallback, useEffect, useId, useRef, useState } from "react"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { placeTooltip, tooltipSpacing } from "../model/tooltip-placement"
import { passageLine, type QuotedPassage } from "../../conversation"
import { composerFieldSelector } from "../model/composer-field"
import { SpeakButton, useSpokenBox } from "../dictation"
import { IconButton } from "./icon-button"
import { DesktopIcon } from "./icons"
import { tooltip } from "./tooltip"
import "./quote-card.css"
import { composing } from "../../dom/composing"

export interface QuoteCardProps {
  readonly passage: QuotedPassage
  readonly anchor: HTMLElement | null
  readonly removeLabel?: string
  readonly isNew?: boolean
  readonly onClose: () => void
  readonly onEdit?: (comment: string) => boolean
  readonly onRemove?: () => void
}

export default function QuoteCard({
  passage,
  anchor,
  removeLabel,
  isNew = false,
  onClose,
  onEdit,
  onRemove,
}: QuoteCardProps) {
  const surface = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  const id = useId()
  const isElement = passage.kind === "element"
  const [refused, setRefused] = useState(false)
  const write = (comment: string) => setRefused(onEdit ? !onEdit(comment) : false)
  const spoken = useSpokenBox({
    name: "a comment",
    text: passage.comment,
    onText: write,
    field,
  })
  const discard = () => {
    onRemove?.()
    anchor?.closest("form")?.querySelector<HTMLElement>(composerFieldSelector)?.focus()
  }
  const place = useCallback(() => {
    const card = surface.current
    if (!card || !anchor?.isConnected) return
    const from = anchor.getBoundingClientRect()
    const { gap, margin } = tooltipSpacing
    const position = placeTooltip(
      from,
      { width: card.offsetWidth, height: card.scrollHeight },
      { width: window.innerWidth, height: window.innerHeight },
      { prefer: isNew ? "below" : "above" },
    )
    const room =
      position.side === "above"
        ? from.top - gap - margin
        : window.innerHeight - from.bottom - gap - margin
    card.style.maxHeight = `${Math.max(0, room)}px`
    const typed = field.current
    if (typed) {
      typed.style.maxHeight = ""
      const over = card.scrollHeight - card.clientHeight
      if (over > 0) typed.style.maxHeight = `${Math.max(24, typed.offsetHeight - over)}px`
    }
    const most = window.innerWidth - card.offsetWidth - margin
    card.style.left = `${Math.max(margin, Math.min(from.left, most))}px`
    card.style.top = `${
      position.side === "above" ? from.top - gap - card.offsetHeight : from.bottom + gap
    }px`
    card.dataset.side = position.side
  }, [anchor, isNew])
  useEffect(() => {
    const card = surface.current
    if (!card) return
    if (!card.matches(":popover-open")) card.showPopover()
    place()
    const typed = field.current
    typed?.focus({ preventScroll: true })
    typed?.setSelectionRange(typed.value.length, typed.value.length)
    window.addEventListener("resize", place)
    document.addEventListener("scroll", place, true)
    const grown = new ResizeObserver(place)
    grown.observe(card)
    return () => {
      grown.disconnect()
      window.removeEventListener("resize", place)
      document.removeEventListener("scroll", place, true)
      if (card.matches(":popover-open")) card.hidePopover()
    }
  }, [place])
  const finish = () => {
    onClose()
    anchor?.focus({ preventScroll: true })
  }
  return (
    <PopoverSurface
      ref={surface}
      id={id}
      popover="auto"
      role="dialog"
      aria-label={isElement ? "Page element" : onEdit ? "Edit quote" : "Quote"}
      className="desktop-quote-card"
      data-quote-card=""
      onToggle={(event) => {
        if (event.target !== event.currentTarget || event.newState !== "closed") return
        const active = event.currentTarget.ownerDocument.activeElement
        if (
          !active ||
          active === event.currentTarget.ownerDocument.body ||
          event.currentTarget.contains(active)
        )
          anchor?.focus({ preventScroll: true })
        onClose()
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return
        event.preventDefault()
        event.stopPropagation()
        finish()
      }}
    >
      {isElement ? (
        <div className="desktop-quote-card-head">
          <details className="desktop-quote-card-element">
            <summary>
              <DesktopIcon name="chevronRight" aria-hidden="true" />
              <span>{passageLine(passage)}</span>
            </summary>
            <blockquote className="desktop-quote-card-passage">
              {passage.quote.slice(passageLine(passage).length + 1)}
            </blockquote>
          </details>
          {onRemove ? (
            <IconButton
              icon="close"
              label="Discard comment"
              size="sm"
              onClick={discard}
            />
          ) : null}
        </div>
      ) : (
        <blockquote className="desktop-quote-card-passage">{passage.quote}</blockquote>
      )}
      {onEdit ? (
        <div className="desktop-quote-card-edit" data-element={isElement || undefined}>
          <textarea
            ref={field}
            aria-label="Comment"
            placeholder={isElement ? "What should change?" : "Add a comment…"}
            rows={2}
            value={spoken.shown}
            readOnly={spoken.isLive}
            aria-describedby={refused ? `${id}-full` : undefined}
            onChange={(event) => write(event.target.value)}
            onKeyDown={(event) => {
              if (event.key !== "Enter" || event.shiftKey || composing(event)) return
              event.preventDefault()
              finish()
            }}
          />
          <SpeakButton spoken={spoken} />
          {onRemove && !isElement ? (
            <button
              type="button"
              className="desktop-quote-card-remove"
              aria-label={removeLabel ?? "Remove quote"}
              {...tooltip("Remove quote", { side: "above" })}
              onClick={discard}
            >
              <DesktopIcon name="delete" aria-hidden="true" />
            </button>
          ) : null}
          {isElement && !spoken.isLive && (!spoken.microphone || spoken.shown.trim()) ? (
            <IconButton
              icon="send"
              label={isNew ? "Add to message" : "Save comment"}
              size="sm"
              shape="pill"
              className="desktop-quote-card-send"
              disabled={!spoken.shown.trim()}
              onClick={finish}
            />
          ) : null}
        </div>
      ) : passage.comment.trim() ? (
        <p className="desktop-quote-card-comment">{passage.comment.trim()}</p>
      ) : null}
      {onEdit ? (
        <p id={`${id}-full`} className="desktop-quote-card-full" role="status">
          {refused ? "This message has no room for a longer comment." : null}
        </p>
      ) : null}
    </PopoverSurface>
  )
}
