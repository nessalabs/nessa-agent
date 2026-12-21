import { useCallback, useEffect, useId, useRef, useState } from "react"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { placeTooltip, tooltipSpacing } from "../model/tooltip-placement"
import {
  quotedCommentFits,
  type QuotedPassage,
  type QuotedSelection,
} from "../workspace/model/quoted-selections"
import { DesktopIcon } from "./icons"
import { tooltip } from "./tooltip"
import "./composer-quotes.css"

export interface ComposerQuotes {
  readonly quotes: readonly QuotedSelection[]
  readonly onEdit: (quoteId: string, comment: string) => void
  readonly onRemove: (quoteId: string) => void
}

export function ComposerQuoteChips({ quotes }: { quotes: ComposerQuotes }) {
  const [open, setOpen] = useState<string | null>(null)
  const shown = quotes.quotes.find((quote) => quote.id === open)
  const chips = useRef(new Map<string, HTMLButtonElement>())
  const close = useCallback(() => setOpen(null), [])
  return quotes.quotes.map((quote) => (
    <li key={quote.id} className="desktop-composer-image desktop-composer-quote">
      <QuoteChip
        passage={quote}
        open={quote.id === open}
        chipRef={(node) => {
          if (node) chips.current.set(quote.id, node)
          else chips.current.delete(quote.id)
        }}
        onOpen={() => setOpen((now) => (now === quote.id ? null : quote.id))}
      />
      <button
        type="button"
        className="desktop-composer-image-remove"
        aria-label={`Remove quote “${excerpt(quote.quote)}”`}
        {...tooltip("Remove quote", { side: "above" })}
        onClick={() => quotes.onRemove(quote.id)}
      >
        <DesktopIcon name="close" />
      </button>
      {shown?.id === quote.id ? (
        <QuoteCard
          key={shown.id}
          passage={shown}
          anchor={chips.current.get(shown.id) ?? null}
          onClose={close}
          onEdit={(comment) => {
            const fits = quotedCommentFits(quotes.quotes, shown.id, comment)
            quotes.onEdit(shown.id, comment)
            return fits
          }}
          onRemove={() => {
            quotes.onRemove(shown.id)
            close()
          }}
        />
      ) : null}
    </li>
  ))
}

export function SentQuoteChips({ passages }: { passages: readonly QuotedPassage[] }) {
  const [open, setOpen] = useState<number | null>(null)
  const chips = useRef(new Map<number, HTMLButtonElement>())
  const shown = open === null ? undefined : passages[open]
  return (
    <>
      <ul className="desktop-sent-quotes" aria-label="Quoted in this message">
        {passages.map((passage, index) => (
          <li key={index}>
            <QuoteChip
              passage={passage}
              open={index === open}
              chipRef={(node) => {
                if (node) chips.current.set(index, node)
                else chips.current.delete(index)
              }}
              onOpen={() => setOpen((now) => (now === index ? null : index))}
            />
          </li>
        ))}
      </ul>
      {shown && open !== null ? (
        <QuoteCard
          key={open}
          passage={shown}
          anchor={chips.current.get(open) ?? null}
          onClose={() => setOpen(null)}
        />
      ) : null}
    </>
  )
}

const EXCERPT = 60

function excerpt(text: string): string {
  const line = text.replace(/\s+/g, " ").trim()
  const chars = [...line]
  return chars.length <= EXCERPT ? line : `${chars.slice(0, EXCERPT - 1).join("")}…`
}

function QuoteChip({
  passage,
  open,
  chipRef,
  onOpen,
}: {
  passage: QuotedPassage
  open: boolean
  chipRef: (node: HTMLButtonElement | null) => void
  onOpen: () => void
}) {
  const comment = passage.comment.trim()
  return (
    <button
      ref={chipRef}
      type="button"
      className="desktop-quote-chip"
      aria-haspopup="dialog"
      aria-expanded={open}
      aria-label={
        comment
          ? `${comment}, on “${excerpt(passage.quote)}”`
          : `Quote “${excerpt(passage.quote)}”`
      }
      onClick={onOpen}
    >
      <span className="desktop-quote-chip-passage">
        <DesktopIcon name="quote" aria-hidden="true" />
        <span>{comment ? passage.quote : "Quote"}</span>
      </span>
      <span className="desktop-quote-chip-said">{comment || passage.quote}</span>
    </button>
  )
}

function QuoteCard({
  passage,
  anchor,
  onClose,
  onEdit,
  onRemove,
}: {
  passage: QuotedPassage
  anchor: HTMLElement | null
  onClose: () => void
  onEdit?: (comment: string) => boolean
  onRemove?: () => void
}) {
  const surface = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  const id = useId()
  const [refused, setRefused] = useState(false)
  const place = useCallback(() => {
    const card = surface.current
    if (!card || !anchor?.isConnected) return
    const from = anchor.getBoundingClientRect()
    const { gap, margin } = tooltipSpacing
    const position = placeTooltip(
      from,
      { width: card.offsetWidth, height: card.scrollHeight },
      { width: window.innerWidth, height: window.innerHeight },
      { prefer: "above" },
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
  }, [anchor])
  useEffect(() => {
    const card = surface.current
    if (!card) return
    if (!card.matches(":popover-open")) card.showPopover()
    place()
    field.current?.focus({ preventScroll: true })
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
      aria-label={onEdit ? "Edit quote" : "Quote"}
      className="desktop-quote-card"
      data-quote-card=""
      onToggle={(event) => {
        if (event.newState !== "closed") return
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
      <blockquote className="desktop-quote-card-passage">{passage.quote}</blockquote>
      {onEdit ? (
        <div className="desktop-quote-card-edit">
          <textarea
            ref={field}
            aria-label="Comment"
            placeholder="Add a comment…"
            rows={2}
            value={passage.comment}
            aria-describedby={refused ? `${id}-full` : undefined}
            onChange={(event) => {
              setRefused(!onEdit(event.target.value))
            }}
            onKeyDown={(event) => {
              if (
                event.key !== "Enter" ||
                event.shiftKey ||
                event.nativeEvent.isComposing
              )
                return
              event.preventDefault()
              finish()
            }}
          />
          {onRemove ? (
            <button
              type="button"
              className="desktop-quote-card-remove"
              aria-label={`Remove quote “${excerpt(passage.quote)}”`}
              {...tooltip("Remove quote", { side: "above" })}
              onClick={() => {
                onRemove()
                anchor
                  ?.closest("form")
                  ?.querySelector<HTMLTextAreaElement>(
                    "textarea:not([data-quote-card] textarea)",
                  )
                  ?.focus()
              }}
            >
              <DesktopIcon name="delete" aria-hidden="true" />
            </button>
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
