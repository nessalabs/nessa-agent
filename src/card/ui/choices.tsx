import { useLayoutEffect, useRef, useState } from "react"

import type { CardChoice } from "../application/card-page"

const PADDING = 12

export function CardChoices({
  question,
  choices,
  picked,
  isOpen = true,
  under,
  onPick,
}: {
  question: string
  choices: readonly CardChoice[]
  picked: string | null
  isOpen?: boolean
  under: string | null
  onPick: (label: string) => void
}) {
  const [isTrack, setIsTrack] = useState(true)
  const group = useRef<HTMLDivElement>(null)
  const [lit, setLit] = useState<{ box: [number, number, number, number] } | null>(null)
  const wanted = picked ?? (isOpen ? under : null)

  useLayoutEffect(() => {
    if (wanted === null) return
    const button = [...(group.current?.querySelectorAll("button") ?? [])].find(
      ({ value }) => value === wanted,
    )
    if (!button) return
    const measure = () => {
      const { offsetLeft, offsetTop, offsetWidth, offsetHeight } = button
      setLit({ box: [offsetLeft, offsetTop, offsetWidth, offsetHeight] })
    }
    measure()
    const sizes = new ResizeObserver(measure)
    sizes.observe(button)
    return () => sizes.disconnect()
  }, [wanted, isTrack])

  useLayoutEffect(() => {
    if (!isTrack) return
    const labels = [...(group.current?.querySelectorAll("button > span") ?? [])]
    const check = () => {
      const isTight = labels.some(
        (label) =>
          (label as HTMLElement).offsetWidth + 2 * PADDING >
          (label.parentElement?.offsetWidth ?? 0),
      )
      if (isTight) setIsTrack(false)
    }
    check()
    const sizes = new ResizeObserver(check)
    for (const label of labels) sizes.observe(label)
    return () => sizes.disconnect()
  }, [isTrack, choices.length])

  const [x, y, width, height] = lit?.box ?? [0, 0, 0, 0]
  return (
    <div
      ref={group}
      role="group"
      aria-label={question}
      className="screen-card-choices"
      data-track={isTrack || undefined}
      style={
        isTrack
          ? { gridTemplateColumns: `repeat(${choices.length}, minmax(0, 1fr))` }
          : {}
      }
    >
      <i
        aria-hidden="true"
        data-on={wanted === null ? undefined : picked === null ? "under" : "picked"}
        style={{ translate: `${x}px ${y}px`, width, height }}
      />
      {choices.map(({ label, means }) => (
        <button
          key={label}
          type="button"
          value={label}
          disabled={picked !== null || !isOpen}
          data-picked={picked === label || undefined}
          title={isTrack ? means : undefined}
          onClick={() => onPick(label)}
        >
          <span>{label}</span>
          {isTrack || !means ? null : (
            <span className="screen-card-quiet nessa-text-4">{means}</span>
          )}
        </button>
      ))}
    </div>
  )
}
