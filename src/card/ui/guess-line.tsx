import { useRef, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react"
import { ChevronsLeftRight, ChevronsUpDown } from "lucide-react"

import { GRID } from "../../sketch"

const KEY_STEP = 20
const KEYS: Readonly<Record<string, number>> = {
  ArrowUp: -KEY_STEP,
  ArrowLeft: -KEY_STEP,
  ArrowDown: KEY_STEP,
  ArrowRight: KEY_STEP,
}

export function GuessLine({
  way,
  at,
  answer,
  onDrag,
}: {
  way: keyof typeof GRID
  at: number | null
  answer: number | null
  onDrag: ((at: number) => void) | null
}) {
  const track = useRef<HTMLDivElement>(null)
  const grabbed = useRef<number | null>(null)
  const length = GRID[way]
  const now = at ?? length / 2
  const put = (to: number) => onDrag?.(Math.round(Math.min(length, Math.max(0, to))))
  const under = ({ clientX, clientY }: PointerEvent) => {
    const box = track.current?.getBoundingClientRect()
    if (!box) return now
    return way === "height"
      ? ((clientY - box.top) / box.height) * length
      : ((clientX - box.left) / box.width) * length
  }
  const spot = (place: number) =>
    ({ "--at": `${(place / length) * 100}%` }) as CSSProperties
  const Knob = way === "height" ? ChevronsUpDown : ChevronsLeftRight

  return (
    <div ref={track} className="screen-card-guess" data-way={way}>
      <i data-on={answer !== null || undefined} style={spot(answer ?? now)} />
      <b style={spot(now)} />
      <div
        role="slider"
        aria-label="Your guess"
        aria-orientation={way === "height" ? "vertical" : "horizontal"}
        aria-valuemin={0}
        aria-valuemax={length}
        aria-valuenow={now}
        aria-disabled={onDrag === null}
        tabIndex={onDrag ? 0 : -1}
        style={spot(now)}
        onPointerDown={(event) => {
          if (!onDrag || grabbed.current !== null || event.button !== 0) return
          event.currentTarget.setPointerCapture(event.pointerId)
          grabbed.current = under(event) - now
        }}
        onPointerMove={(event) => {
          if (grabbed.current !== null) put(under(event) - grabbed.current)
        }}
        onLostPointerCapture={() => {
          grabbed.current = null
        }}
        onKeyDown={(event: KeyboardEvent) => {
          const by = Object.hasOwn(KEYS, event.key) ? KEYS[event.key] : undefined
          if (by === undefined || !onDrag) return
          event.preventDefault()
          put(now + by)
        }}
      >
        <span>
          <Knob aria-hidden="true" />
        </span>
      </div>
    </div>
  )
}
