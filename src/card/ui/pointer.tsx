import type { CardPlace } from "../application/card-page"

const SHAPE = "M5.5 5.5 16.5 9.6 11.4 11.4 9.6 16.5Z"

export function Pointer({ place }: { place: CardPlace }) {
  const { tip, isTipLeft, isTipAbove } = place
  if (!tip) return null
  return (
    <svg
      className="screen-card-pointer"
      style={{
        left: tip.x,
        top: tip.y,
        transform: `scale(${isTipLeft ? -1 : 1}, ${isTipAbove ? -1 : 1})`,
      }}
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
