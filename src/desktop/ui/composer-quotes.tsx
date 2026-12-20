import { useCallback, useEffect, useId, useRef, useState } from "react"
import { Quote, Trash2 } from "lucide-react"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { placeTooltip } from "../model/tooltip-placement"
import type { QuotedPassage, QuotedSelection } from "../workspace/model/quoted-selections"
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
  if (quotes.quotes.length === 0) return null
  return (
    <>
      <ul className="desktop-composer-quotes" aria-label="Quotes to send">
        {quotes.quotes.map((quote) => (
          <li key={quote.id} className="desktop-composer-quote">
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
          </li>
        ))}
      </ul>
      {shown ? (
        <QuoteCard
          key={shown.id}
          passage={shown}
          anchor={chips.current.get(shown.id) ?? null}
          onClose={close}
          onEdit={(comment) => quotes.onEdit(shown.id, comment)}
          onRemove={() => {
            quotes.onRemove(shown.id)
            close()
          }}
        />
      ) : null}
    </>
  )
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
      <span className="desktop-quote-chip-said">{comment || passage.quote}</span>
      <span className="desktop-quote-chip-passage">
        <Quote aria-hidden="true" />
        <span>{comment ? passage.quote : "Quote"}</span>
      </span>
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
  onEdit?: (comment: string) => void
  onRemove?: () => void
}) {
  const surface = useRef<HTMLDivElement>(null)
  const field = useRef<HTMLTextAreaElement>(null)
  const id = useId()
  const place = useCallback(() => {
    const card = surface.current
    if (!card || !anchor?.isConnected) return
    const position = placeTooltip(
      anchor.getBoundingClientRect(),
      { width: card.offsetWidth, height: card.offsetHeight },
      { width: window.innerWidth, height: window.innerHeight },
      { prefer: "above" },
    )
    const from = anchor.getBoundingClientRect()
    const most = window.innerWidth - card.offsetWidth - 8
    card.style.left = `${Math.max(8, Math.min(from.left, most))}px`
    card.style.top = `${position.y}px`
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
    return () => {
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
            onChange={(event) => onEdit(event.target.value)}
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
              <Trash2 aria-hidden="true" />
            </button>
          ) : null}
        </div>
      ) : passage.comment.trim() ? (
        <p className="desktop-quote-card-comment">{passage.comment.trim()}</p>
      ) : null}
    </PopoverSurface>
  )
}
