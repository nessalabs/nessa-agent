import { useCallback, useEffect, useState, type RefObject } from "react"
import { MessageSquare, Quote } from "lucide-react"
import {
  SelectionTooltip,
  SelectionTooltipAction,
  SelectionTooltipCompose,
  SelectionTooltipComposeTrigger,
  SelectionTooltipLabel,
  SelectionTooltipPanel,
  SelectionTooltipSeparator,
} from "@nessa-ui/react/selection-tooltip"
import { addComposerQuote } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import {
  QUOTED_SELECTION_LIMITS,
  quotedPassageOf,
  type QuotedSelectionRefusal,
} from "../../model/quoted-selections"
import "./quote-selection.css"

const ROOM_ABOVE = 56
const HALF_WIDTH = 120

interface Place {
  readonly quote: string
  readonly left: number
  readonly top: number
  readonly below: boolean
}

const FIELDS = "input, textarea, select, [contenteditable=''], [contenteditable='true']"

function placeOf(surface: HTMLElement): Place | undefined {
  const selection = surface.ownerDocument.getSelection()
  if (!selection?.rangeCount || selection.isCollapsed) return undefined
  const { anchorNode, focusNode } = selection
  if (!anchorNode || !focusNode) return undefined
  if (!surface.contains(anchorNode) || !surface.contains(focusNode)) return undefined
  const within = (node: Node) =>
    (node instanceof Element ? node : node.parentElement)?.closest(
      `${FIELDS}, [data-quote-selection]`,
    )
  if (within(anchorNode) || within(focusNode)) return undefined
  const quote = selection.toString()
  if (!quotedPassageOf(quote, "")) return undefined
  const range = selection.getRangeAt(0).getBoundingClientRect()
  const box = surface.getBoundingClientRect()
  const below = range.top - box.top < ROOM_ABOVE
  const middle = range.left + range.width / 2 - box.left
  return {
    quote,
    left: Math.min(
      Math.max(middle, HALF_WIDTH),
      Math.max(box.width - HALF_WIDTH, HALF_WIDTH),
    ),
    top: (below ? range.bottom : range.top) - box.top + surface.scrollTop,
    below,
  }
}

export function QuoteSelection({
  sessionId,
  surface,
}: {
  sessionId: string
  surface: RefObject<HTMLElement | null>
}) {
  const dispatch = useWorkspaceDispatch()
  const [place, setPlace] = useState<Place>()
  const [composing, setComposing] = useState(false)
  const [refused, setRefused] = useState<QuotedSelectionRefusal | null>(null)
  const dismiss = useCallback(() => {
    setPlace(undefined)
    setComposing(false)
    setRefused(null)
  }, [])
  useEffect(() => {
    const root = surface.current
    if (!root) return
    const inPill = (event: Event) =>
      (event.target as Element | null)?.closest?.("[data-quote-selection]") != null
    const locate = (event: Event) => {
      if (inPill(event)) return
      const next = placeOf(root)
      setPlace(next)
      setComposing(false)
      setRefused(null)
    }
    const press = (event: Event) => {
      if (!inPill(event)) dismiss()
    }
    const key = (event: KeyboardEvent) => {
      if (inPill(event)) return
      if (event.key === "Escape") {
        dismiss()
        return
      }
      if (event.shiftKey || event.key.startsWith("Arrow")) locate(event)
    }
    root.addEventListener("pointerup", locate)
    root.addEventListener("keyup", key)
    root.addEventListener("pointerdown", press)
    return () => {
      root.removeEventListener("pointerup", locate)
      root.removeEventListener("keyup", key)
      root.removeEventListener("pointerdown", press)
    }
  }, [surface, dismiss])
  if (!place) return null
  const add = (comment: string) => {
    const refusal = dispatch(addComposerQuote({ sessionId, quote: place.quote, comment }))
    if (refusal) {
      setRefused(refusal)
      setComposing(false)
      return
    }
    surface.current?.ownerDocument.getSelection()?.removeAllRanges()
    dismiss()
  }
  return (
    <SelectionTooltip
      className="workspace-quote-selection"
      data-quote-selection=""
      data-below={place.below || undefined}
      side={place.below ? "bottom" : "top"}
      style={{ left: place.left, top: place.top }}
      aria-label="Quote the selection"
      composing={composing}
      onComposingChange={setComposing}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || composing) return
        event.preventDefault()
        dismiss()
      }}
    >
      <SelectionTooltipComposeTrigger aria-label="Comment">
        <MessageSquare aria-hidden="true" />
        <SelectionTooltipLabel>Comment</SelectionTooltipLabel>
      </SelectionTooltipComposeTrigger>
      <SelectionTooltipSeparator />
      <SelectionTooltipAction aria-label="Quote" onClick={() => add("")}>
        <Quote aria-hidden="true" />
        <SelectionTooltipLabel>Quote</SelectionTooltipLabel>
      </SelectionTooltipAction>
      <SelectionTooltipCompose
        aria-label="Comment on the selection"
        placeholder="Add a comment…"
        submitLabel="Add to message"
        onSubmit={add}
      />
      {refused === "too-many" ? (
        <SelectionTooltipPanel className="workspace-quote-selection-note" role="status">
          A message can carry {QUOTED_SELECTION_LIMITS.quotes} quotes.
        </SelectionTooltipPanel>
      ) : null}
    </SelectionTooltip>
  )
}
