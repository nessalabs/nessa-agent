import { Suspense, useCallback, useRef, useState } from "react"
import { lazySurface, SurfaceBoundary } from "../lazy/lazy-surface"
import {
  passageLine,
  quotedCommentFits,
  type QuotedPassage,
  type QuotedSelection,
} from "../workspace/model/quoted-selections"
import { DesktopIcon } from "./icons"
import { tooltip } from "./tooltip"
import "./composer-quotes.css"

const noPictures: ReadonlyMap<string, string> = new Map()

export const quoteCardSurface = lazySurface("Quote card", () => import("./quote-card"))

export interface ComposerQuotes {
  readonly quotes: readonly QuotedSelection[]
  readonly onEdit: (quoteId: string, comment: string) => void
  readonly onRemove: (quoteId: string) => void
}

const nounOf = ({ kind }: QuotedPassage) => (kind === "element" ? "element" : "quote")
const removeLabel = (passage: QuotedPassage) =>
  `Remove ${nounOf(passage)} “${excerpt(passageLine(passage))}”`

export function ComposerQuoteChips({
  quotes,
  pictures = noPictures,
}: {
  quotes: ComposerQuotes
  pictures?: ReadonlyMap<string, string>
}) {
  const [open, setOpen] = useState<string | null>(null)
  const shown = quotes.quotes.find((quote) => quote.id === open)
  const chips = useRef(new Map<string, HTMLButtonElement>())
  const close = useCallback(() => setOpen(null), [])
  return quotes.quotes.map((quote) => (
    <li key={quote.id} className="desktop-composer-image desktop-composer-quote">
      <QuoteChip
        passage={quote}
        picture={
          quote.pictureId === undefined ? undefined : pictures.get(quote.pictureId)
        }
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
        aria-label={removeLabel(quote)}
        {...tooltip(`Remove ${nounOf(quote)}`, { side: "above" })}
        onClick={() => quotes.onRemove(quote.id)}
      >
        <DesktopIcon name="close" />
      </button>
      {shown?.id === quote.id ? (
        <SurfaceBoundary place="overlay" onClose={close}>
          <Suspense fallback={null}>
            <quoteCardSurface.Surface
              key={shown.id}
              passage={shown}
              anchor={chips.current.get(shown.id) ?? null}
              removeLabel={removeLabel(shown)}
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
          </Suspense>
        </SurfaceBoundary>
      ) : null}
    </li>
  ))
}

export function SentQuoteChips({ passages }: { passages: readonly QuotedPassage[] }) {
  const [open, setOpen] = useState<number | null>(null)
  const chips = useRef(new Map<number, HTMLButtonElement>())
  const shown = open === null ? undefined : passages[open]
  const close = useCallback(() => setOpen(null), [])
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
        <SurfaceBoundary place="overlay" onClose={close}>
          <Suspense fallback={null}>
            <quoteCardSurface.Surface
              key={open}
              passage={shown}
              anchor={chips.current.get(open) ?? null}
              onClose={close}
            />
          </Suspense>
        </SurfaceBoundary>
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
  picture,
  open,
  chipRef,
  onOpen,
}: {
  passage: QuotedPassage
  picture?: string
  open: boolean
  chipRef: (node: HTMLButtonElement | null) => void
  onOpen: () => void
}) {
  const comment = passage.comment.trim()
  const said = passageLine(passage)
  const noun = passage.kind === "element" ? "Page element" : "Quote"
  return (
    <button
      ref={chipRef}
      type="button"
      className="desktop-quote-chip"
      data-pictured={picture ? "" : undefined}
      aria-haspopup="dialog"
      aria-expanded={open}
      aria-label={
        comment ? `${comment}, on “${excerpt(said)}”` : `${noun} “${excerpt(said)}”`
      }
      onClick={onOpen}
    >
      {picture ? (
        <img alt="" className="desktop-quote-chip-picture" src={picture} />
      ) : null}
      <span className="desktop-quote-chip-passage">
        <DesktopIcon
          name={passage.kind === "element" ? "pickElement" : "quote"}
          aria-hidden="true"
        />
        <span>{comment ? said : noun}</span>
      </span>
      <span className="desktop-quote-chip-said">{comment || said}</span>
    </button>
  )
}
