import { useLayoutEffect, useRef, useState } from "react"

import type { CardChoice } from "../application/card-page"

const TRACK = 320
const SHORTEST = 58
const LETTER = 8.5
const AROUND = 26

export function fitsOneTrack(choices: readonly CardChoice[]): boolean {
  const longest = Math.max(...choices.map(({ label }) => [...label].length))
  return Math.max(SHORTEST, longest * LETTER + AROUND) * choices.length <= TRACK
}

export function CardChoices({
  question,
  choices,
  picked,
  under,
  onPick,
}: {
  question: string
  choices: readonly CardChoice[]
  picked: string | null
  under: string | null
  onPick: (label: string) => void
}) {
  const isTrack = fitsOneTrack(choices)
  const group = useRef<HTMLDivElement>(null)
  const [lit, setLit] = useState<{ box: [number, number, number, number] } | null>(null)
  const wanted = picked ?? under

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
  }, [wanted])

  const [x, y, width, height] = lit?.box ?? [0, 0, 0, 0]
  return (
    <div
      ref={group}
      role="group"
      aria-label={question}
      className="screen-card-choices"
      data-track={isTrack || undefined}
      style={isTrack ? { gridTemplateColumns: `repeat(${choices.length}, 1fr)` } : {}}
    >
      <i
        aria-hidden="true"
        data-on={wanted === null ? undefined : picked === null ? "under" : "picked"}
        style={{ transform: `translate(${x}px, ${y}px)`, width, height }}
      />
      {choices.map(({ label, means }) => (
        <button
          key={label}
          type="button"
          value={label}
          disabled={picked !== null}
          data-picked={picked === label || undefined}
          title={isTrack ? means : undefined}
          onClick={() => onPick(label)}
        >
          <span>{label}</span>
          {isTrack ? null : (
            <span className="screen-card-quiet nessa-text-4">{means}</span>
          )}
        </button>
      ))}
    </div>
  )
}
