import { useEffect, useRef, type ReactNode } from "react"
import { moreWords } from "../model/words"
import type { ShownParts } from "./use-parts"

export function PartedList<T>({
  parts,
  render,
  label,
  className,
}: {
  parts: ShownParts<T>
  render: (item: T, at: number) => ReactNode
  label: string
  className?: string
}) {
  const { items, left, state, onMore } = parts
  const list = useRef<HTMLUListElement>(null)
  const more = useRef<HTMLButtonElement>(null)
  const pressedAt = useRef<number>(undefined)
  useEffect(() => {
    const at = pressedAt.current
    if (at === undefined || state === "waiting") return
    pressedAt.current = undefined
    const focused = document.activeElement
    const isHere = focused === more.current || focused?.contains(list.current)
    if (items.length <= at || !isHere) return
    list.current?.children[at]
      ?.querySelector<HTMLElement>("button, input")
      ?.focus({ preventScroll: true })
  }, [items.length, state])
  return (
    <>
      <ul ref={list} className={className} aria-label={label}>
        {items.map(render)}
      </ul>
      {left > 0 ? (
        <button
          ref={more}
          type="button"
          className="scorecard-more"
          aria-disabled={state === "waiting" || undefined}
          onClick={() => {
            pressedAt.current = items.length
            onMore()
          }}
        >
          {state === "refused" ? "Couldn’t get more. Try again" : moreWords(left)}
        </button>
      ) : null}
    </>
  )
}
