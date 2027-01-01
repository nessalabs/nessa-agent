import type { Ref } from "react"

const SHAPE = "M5.5 5.5 16.5 9.6 11.4 11.4 9.6 16.5Z"

export function Pointer({
  ref,
  isLeft,
  isAbove,
}: {
  ref: Ref<SVGSVGElement>
  isLeft: boolean
  isAbove: boolean
}) {
  return (
    <svg
      ref={ref}
      className="screen-card-pointer"
      style={{ transform: `scale(${isLeft ? -1 : 1}, ${isAbove ? -1 : 1})` }}
      width="28"
      height="28"
      viewBox="0 0 22 22"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={SHAPE} className="screen-card-pointer-edge" />
      <path d={SHAPE} className="screen-card-pointer-fill" />
    </svg>
  )
}
