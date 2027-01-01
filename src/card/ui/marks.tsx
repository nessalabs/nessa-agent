import {
  useEffect,
  useLayoutEffect,
  useRef,
  type CSSProperties,
  type RefObject,
} from "react"

import { inkOf, type Spot } from "../../sketch"
import type { CardPlace, PageMark, PutMark } from "../application/card-page"
import { noPen, penAt, type PenWork } from "../application/pen"
import { Pointer } from "./pointer"

function pathIn({ path, from, to }: PageMark, put: PutMark): readonly Spot[] {
  const along = (
    at: number,
    [low, high]: [number, number],
    [start, end]: [number, number],
  ) => (high === low ? start : start + ((at - low) / (high - low)) * (end - start))
  return path.map(({ x, y }) => ({
    x: along(x, [from.x, to.x], [put.from.x, put.to.x]),
    y: along(y, [from.y, to.y], [put.from.y, put.to.y]),
  }))
}

const isReduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches

export function Marks({
  marks,
  place,
  hasTip,
  isWriting,
  labels,
}: {
  marks: readonly PageMark[]
  place: CardPlace | null
  hasTip: boolean
  isWriting: boolean
  labels: RefObject<(HTMLElement | null)[]>
}) {
  const root = useRef<HTMLDivElement>(null)
  const pointer = useRef<SVGSVGElement>(null)
  const pen = useRef(noPen)
  const put = place?.marks ?? []
  const tip = hasTip ? (place?.tip ?? null) : null
  const mouse = useRef<Spot | null>(null)
  mouse.current ??= place?.mouse ?? null

  useLayoutEffect(() => {
    for (const ink of root.current?.querySelectorAll<SVGPathElement>(
      "g[data-mark] path",
    ) ?? [])
      if (!ink.style.strokeDashoffset) ink.style.strokeDashoffset = "1"
  })

  useEffect(() => {
    if (!root.current || !pointer.current || !place) return
    const shown = pointer.current
    const groups = [...root.current.querySelectorAll<SVGGElement>("g[data-mark]")]
    const inks = groups.flatMap((group) => {
      const all = [...group.querySelectorAll("path")]
      const half = all.length / 2
      return all.slice(half).map((ink, at) => ({ ink, edge: all[at], group }))
    })
    const lengths = inks.map(({ ink }) => ink.getTotalLength())
    const work: PenWork = {
      paths: inks.map(({ ink }, at) => {
        const length = lengths[at] ?? 0
        return { from: ink.getPointAtLength(0), to: ink.getPointAtLength(length), length }
      }),
      tip,
      mouse: mouse.current,
      isWriting,
    }
    const paint = (now: number): boolean => {
      const step = penAt(pen.current, work, isReduced() ? Infinity : now)
      pen.current = step.pen
      inks.forEach(({ ink, edge }, at) => {
        const part = at < step.pen.drawn ? 1 : at === step.pen.drawn ? step.drawing : 0
        for (const each of [ink, edge])
          each?.style.setProperty("stroke-dashoffset", `${1 - part}`)
      })
      const left = new Set(inks.slice(step.pen.drawn).map(({ group }) => group))
      groups.forEach((group) =>
        labels.current[Number(group.dataset.mark)]?.toggleAttribute(
          "data-drawn",
          !left.has(group),
        ),
      )
      const drawn = inks[step.pen.drawn]?.ink
      const at =
        drawn && step.drawing > 0
          ? drawn.getPointAtLength(step.drawing * (lengths[step.pen.drawn] ?? 0))
          : step.at
      shown.style.opacity = `${at ? step.opacity : 0}`
      if (at) shown.style.translate = `${at.x}px ${at.y}px`
      return step.isDone
    }
    let frame = 0
    const run = (now: number) => {
      if (!paint(now)) frame = requestAnimationFrame(run)
    }
    frame = requestAnimationFrame(run)
    return () => cancelAnimationFrame(frame)
  }, [marks, place, tip, isWriting, labels])

  return (
    <div ref={root} className="screen-card-marks sketch-colors" aria-hidden="true">
      <svg width="100%" height="100%">
        {marks.map((mark, at) => {
          const there = put[at]
          if (!there) return null
          const ink = inkOf({ kind: mark.kind, path: pathIn(mark, there) }, there)
          return (
            <g key={at} data-mark={at} data-color={mark.color ?? undefined}>
              {ink.map((stroke, part) => (
                <path key={`edge ${part}`} d={stroke} pathLength="1" data-edge />
              ))}
              {ink.map((stroke, part) => (
                <path key={part} d={stroke} pathLength="1" />
              ))}
            </g>
          )
        })}
      </svg>
      {marks.map(({ label, color }, at) =>
        label === null ? null : (
          <span
            key={at}
            ref={(element) => {
              labels.current[at] = element
              return () => void (labels.current[at] = null)
            }}
            className="nessa-text-5"
            data-color={color ?? undefined}
            data-put={(put[at]?.label && true) || undefined}
            style={{ left: put[at]?.label?.x, top: put[at]?.label?.y } as CSSProperties}
          >
            {label}
          </span>
        ),
      )}
      <Pointer
        ref={pointer}
        isLeft={tip !== null && place?.isTipLeft === true}
        isAbove={tip !== null && place?.isTipAbove === true}
      />
    </div>
  )
}
