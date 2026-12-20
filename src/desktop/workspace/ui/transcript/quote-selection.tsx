import { useCallback, useEffect, useRef, useState, type RefObject } from "react"
import { DesktopIcon } from "../../../ui/icons"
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
import { selectionPlace } from "../../../ui/selection-place"
import "./quote-selection.css"

const PILL = { roomAbove: 56, halfWidth: 120 }
const QUOTING = "workspace-quote-selection"

interface Place {
  readonly quote: string
  readonly range: Range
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
  return {
    quote,
    range: selection.getRangeAt(0).cloneRange(),
    ...selectionPlace(
      selection.getRangeAt(0).getBoundingClientRect(),
      surface.getBoundingClientRect(),
      surface.scrollTop,
      PILL,
    ),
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
  const composingNow = useRef(false)
  composingNow.current = composing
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
      if (event.key !== "Tab") locate(event)
    }
    const changed = () => {
      const active = document.activeElement
      if (active?.closest("[data-quote-selection]")) return
      if (!composingNow.current && !placeOf(root)) {
        setPlace(undefined)
        setRefused(null)
      }
    }
    const document = root.ownerDocument
    document.addEventListener("selectionchange", changed)
    root.addEventListener("pointerup", locate)
    root.addEventListener("keyup", key)
    root.addEventListener("pointerdown", press)
    return () => {
      root.removeEventListener("pointerup", locate)
      root.removeEventListener("keyup", key)
      root.removeEventListener("pointerdown", press)
      document.removeEventListener("selectionchange", changed)
    }
  }, [surface, dismiss])
  const marked = composing ? place?.range : undefined
  useEffect(() => {
    if (!marked || typeof CSS === "undefined" || !("highlights" in CSS)) return
    CSS.highlights.set(QUOTING, new Highlight(marked))
    return () => {
      CSS.highlights.delete(QUOTING)
    }
  }, [marked])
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
        <DesktopIcon name="ownWords" aria-hidden="true" />
        <SelectionTooltipLabel>Comment</SelectionTooltipLabel>
      </SelectionTooltipComposeTrigger>
      <SelectionTooltipSeparator />
      <SelectionTooltipAction aria-label="Quote" onClick={() => add("")}>
        <DesktopIcon name="quote" aria-hidden="true" />
        <SelectionTooltipLabel>Quote</SelectionTooltipLabel>
      </SelectionTooltipAction>
      <SelectionTooltipCompose
        aria-label="Comment on the selection"
        placeholder="Add a comment…"
        submitLabel="Add to message"
        onSubmit={add}
      />
      {refused === "too-many" || refused === "too-long" ? (
        <SelectionTooltipPanel className="workspace-quote-selection-note" role="status">
          {refused === "too-many"
            ? `A message can carry ${QUOTED_SELECTION_LIMITS.quotes} quotes.`
            : "This message has no room for another quote."}
        </SelectionTooltipPanel>
      ) : null}
    </SelectionTooltip>
  )
}
