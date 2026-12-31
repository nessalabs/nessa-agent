import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type RefObject,
} from "react"
import {
  quotedPassageOf,
  type QuotedPassage,
  type QuotedSelectionRefusal,
} from "../model"
import { selectionPlace, type SelectionPlace } from "./selection-place"

const ROOM_ABOVE = 56
const EDGE = 8
const PILL = "[data-quote-selection]"
const QUOTING = "nessa-quoted-words"
const FIELDS = "input, textarea, select, [contenteditable=''], [contenteditable='true']"

export type QuoteRefusal = QuotedSelectionRefusal | "not-sent"

interface Place {
  readonly quote: string
  readonly range: Range
  readonly at: (halfWidth: number) => SelectionPlace
}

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
  const passage = quotedPassageOf(selection.toString(), "")
  if (!passage) return undefined
  const range = selection.getRangeAt(0).cloneRange()
  return { quote: passage.quote, range, at: beside(range, surface) }
}

function beside(range: Range, surface: HTMLElement): Place["at"] {
  const words = range.getBoundingClientRect()
  const box = surface.getBoundingClientRect()
  const { scrollTop } = surface
  return (halfWidth) =>
    selectionPlace(words, box, scrollTop, { roomAbove: ROOM_ABOVE, halfWidth })
}

export function useQuotedWords(
  surface: RefObject<HTMLElement | null>,
  onAdd: (passage: QuotedPassage) => QuoteRefusal | null,
  halfWidth: { readonly resting: number; readonly composing: number },
) {
  const [place, setPlace] = useState<Place>()
  const [byKeyboard, setByKeyboard] = useState(false)
  const [composing, setComposing] = useState(false)
  const composingNow = useRef(false)
  composingNow.current = composing
  const [refused, setRefused] = useState<QuoteRefusal | null>(null)
  const [comment, setComment] = useState("")
  const dismiss = useCallback(() => {
    setPlace(undefined)
    setComposing(false)
    setRefused(null)
    setComment("")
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
      setByKeyboard(event.type === "keyup")
      setComposing(false)
      setRefused(null)
      setComment("")
    }
    const press = (event: Event) => {
      if (!inPill(event)) dismiss()
    }
    const key = (event: KeyboardEvent) => {
      if (inPill(event)) return
      if (event.key !== "Tab" && event.key !== "Escape") locate(event)
    }
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !inPill(event)) dismiss()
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
    document.addEventListener("keydown", escape)
    document.addEventListener("pointerdown", press)
    return () => {
      root.removeEventListener("pointerup", locate)
      root.removeEventListener("keyup", key)
      document.removeEventListener("keydown", escape)
      document.removeEventListener("pointerdown", press)
      document.removeEventListener("selectionchange", changed)
    }
  }, [surface, dismiss])
  const wasInSight = useRef(false)
  const isOpen = place !== undefined
  useEffect(() => {
    const root = surface.current
    if (!isOpen || !root || typeof ResizeObserver === "undefined") return
    let height = root.clientHeight
    const watch = new ResizeObserver(() => {
      const pill = root.querySelector(PILL)?.getBoundingClientRect()
      const { top } = root.getBoundingClientRect()
      wasInSight.current = !!pill && pill.top >= top && pill.bottom <= top + height
      height = root.clientHeight
      setPlace((was) =>
        was && !was.range.collapsed ? { ...was, at: beside(was.range, root) } : was,
      )
    })
    watch.observe(root)
    return () => watch.disconnect()
  }, [isOpen, surface])
  useLayoutEffect(() => {
    const root = surface.current
    const pill = root?.querySelector(PILL)
    if (!wasInSight.current || !root || !pill) return
    wasInSight.current = false
    const below =
      pill.getBoundingClientRect().bottom + EDGE - root.getBoundingClientRect().bottom
    if (below > 0) root.scrollTop += below
  }, [place, surface])
  const marked = composing ? place?.range : undefined
  useEffect(() => {
    if (!marked || typeof CSS === "undefined" || !("highlights" in CSS)) return
    CSS.highlights.set(QUOTING, new Highlight(marked))
    return () => {
      CSS.highlights.delete(QUOTING)
    }
  }, [marked])
  if (!place) return null
  return {
    place: place.at(composing ? halfWidth.composing : halfWidth.resting),
    byKeyboard,
    composing,
    onComposingChange: setComposing,
    comment,
    onCommentChange: setComment,
    refused,
    onDismiss: dismiss,
    onSubmit: (words: string) => {
      const refusal = onAdd({ quote: place.quote, comment: words })
      if (refusal) {
        setRefused(refusal)
        return
      }
      surface.current?.ownerDocument.getSelection()?.removeAllRanges()
      dismiss()
    },
  }
}

export type QuotedWords = NonNullable<ReturnType<typeof useQuotedWords>>
