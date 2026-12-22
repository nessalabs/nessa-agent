import { useEffect, useState, type CSSProperties, type RefObject } from "react"
import type { DocumentEditorHandle } from "@nessa-ui/react/document-editor"
import { lisbonNotes } from "./sample-ids"
import { softInkOf } from "./trip-app"

const line = "Friday’s dinner is on Maya: bacalhau à Brás."
const anchor = "Alfama is steep, so pack flat shoes."

const places: Readonly<Record<string, readonly string[]>> = {
  Maya: [line, anchor],
  Tom: ["lovely and very full", "Sintra on Sunday"],
  Priya: ["Check-in is from 15:00"],
  Ken: ["about half an hour"],
  Rita: ["Who cooks on Friday night"],
  Saurav: ["short walk from the cathedral", "hold bags from noon"],
}

export function useDocTyping(
  editor: RefObject<DocumentEditorHandle | null>,
  surface: RefObject<HTMLElement | null>,
  on: boolean,
) {
  useEffect(() => {
    if (!on) return
    let at = 0
    let stopped = false
    const stop = () => {
      stopped = true
    }
    const node = surface.current
    node?.addEventListener("pointerdown", stop)
    node?.addEventListener("keydown", stop)
    let timer = window.setTimeout(function type() {
      if (stopped || at >= line.length) return
      at = Math.min(line.length, at + 2)
      const typed = line.slice(0, at).trimEnd()
      editor.current?.replaceMarkdown(
        lisbonNotes.replace(anchor, `${anchor}\n- ${typed}`),
      )
      timer = window.setTimeout(type, 110)
    }, 2400)
    return () => {
      window.clearTimeout(timer)
      node?.removeEventListener("pointerdown", stop)
      node?.removeEventListener("keydown", stop)
    }
  }, [editor, surface, on])
}

const restAfter = 20

interface Caret {
  readonly name: string
  readonly x: number
  readonly y: number
  readonly height: number
  readonly moved: number
}

function caretAfter(
  root: HTMLElement,
  quote: string,
  whole = false,
): DOMRect | undefined {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  while (walker.nextNode()) {
    const node = walker.currentNode
    const held = node.textContent ?? ""
    const at = whole && !held.startsWith(quote) ? -1 : held.indexOf(quote)
    if (at < 0) continue
    const range = document.createRange()
    range.setStart(node, at + quote.length - 1)
    range.setEnd(node, at + quote.length)
    return range.getBoundingClientRect()
  }
  return undefined
}

function caretOf(root: HTMLElement, name: string, turn: number): DOMRect | undefined {
  if (name === "Maya") {
    for (let end = line.length; end > 2; end -= 1) {
      const found = caretAfter(root, line.slice(0, end).trimEnd(), true)
      if (found) return found
    }
    return caretAfter(root, anchor)
  }
  const quotes = places[name] ?? []
  const quote = quotes[Math.floor(turn / 60) % Math.max(1, quotes.length)]
  return quote ? caretAfter(root, quote) : undefined
}

export function DocCursors({
  surface,
  names,
}: {
  surface: RefObject<HTMLElement | null>
  names: readonly string[]
}) {
  const [carets, setCarets] = useState<readonly Caret[]>([])
  const [now, setNow] = useState(0)
  const listed = names.join(" ")
  useEffect(() => {
    let turn = 0
    let last: readonly Caret[] = []
    const measure = () => {
      const root = surface.current
      if (!root) return
      turn += 1
      const box = root.getBoundingClientRect()
      const next = listed.split(" ").flatMap((name): Caret[] => {
        const rect = caretOf(root, name, turn)
        if (!rect) return []
        const x = rect.right - box.left + root.scrollLeft
        const y = rect.top - box.top + root.scrollTop
        const before = last.find((each) => each.name === name)
        const still = before?.x === x && before.y === y
        const moved = still ? before.moved : turn
        return [{ name, x, y, height: rect.height, moved }]
      })
      last = next
      setNow(turn)
      setCarets(next)
    }
    measure()
    const timer = window.setInterval(measure, 120)
    return () => window.clearInterval(timer)
  }, [surface, listed])
  return (
    <div className="pm-carets" aria-hidden="true">
      {carets.map((caret) => (
        <span
          key={caret.name}
          className="pm-caret"
          data-name={caret.name}
          data-resting={now - caret.moved > restAfter || undefined}
          style={
            {
              "--ink": softInkOf(caret.name),
              height: caret.height,
              transform: `translate(${caret.x}px, ${caret.y}px)`,
            } as CSSProperties
          }
        >
          <b>{caret.name}</b>
        </span>
      ))}
    </div>
  )
}
