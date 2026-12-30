import type { CSSProperties, ReactNode, RefObject } from "react"
import type { FoldFaces } from "../adapters/browser/fold-faces"
import { bentAt, eyeAway, isShut, leafOf, type Side } from "../model/fold"
import { isLying } from "../model/held"
import type { PhoneModel } from "../model/phones"

type Style = CSSProperties & Record<`--${string}`, number | string>

const shadeAt = (degrees: number) =>
  0.34 * (1 - Math.abs(Math.cos((degrees * Math.PI) / 180)))

function Face({
  part,
  shade,
  canvas,
  children,
}: {
  part: keyof FoldFaces
  shade: number
  canvas: (canvas: HTMLCanvasElement | null) => void
  children?: ReactNode
}) {
  return (
    <div className="fold-face" data-part={part}>
      <div className="fold-glass">
        <div className="fold-screen">
          <canvas ref={canvas} className="phone-picture" aria-hidden="true" />
          <div className="fold-over">{children}</div>
        </div>
      </div>
      <span className="fold-shade" style={{ opacity: shade }} />
    </div>
  )
}

export function FoldBody({
  model,
  degrees,
  roll,
  side,
  isAtRest = false,
  faces,
  leaf,
  children,
}: {
  model: PhoneModel
  degrees: number
  roll: number
  side: Side
  isAtRest?: boolean
  faces?: RefObject<FoldFaces>
  leaf?: RefObject<HTMLDivElement | null>
  children: ReactNode
}) {
  const { yaw, raise, shift, wide } = bentAt(degrees)
  const isBentShut = isShut(degrees)
  const isLitSeen = isBentShut === (side === "outside")
  const { shape, rim, rimHigh } = leafOf(model)
  const style: Style = {
    "--fold-shape": shape,
    "--fold-rim": rim,
    "--fold-rim-high": rimHigh,
    "--fold-wide": wide,
    "--fold-eye": eyeAway,
    "--phone-lying": isLying(roll) ? 1 : 0,
    "--phone-roll": `${roll}deg`,
  }
  const take = (part: keyof FoldFaces) => (canvas: HTMLCanvasElement | null) => {
    if (faces) faces.current[part] = canvas
  }
  const on = (part: keyof FoldFaces) =>
    (part === "outside") === (side === "outside") ? children : null
  return (
    <div
      className="phone-fold"
      data-bent={isBentShut ? "shut" : "spread"}
      data-lit={isAtRest && isLitSeen ? side : undefined}
      style={style}
    >
      <span className="fold-shadow" />
      <div
        className="fold-turner"
        style={{
          transform: `translateX(calc(var(--fold-leaf) * ${shift})) rotateY(${yaw}deg)`,
        }}
      >
        <div className="fold-leaf" data-leaf="right">
          <Face part="right" shade={shadeAt(yaw)} canvas={take("right")}>
            {on("right")}
          </Face>
        </div>
        <div
          ref={leaf}
          className="fold-leaf"
          data-leaf="left"
          style={{ transform: `rotateY(${raise}deg)` }}
        >
          <Face part="left" shade={shadeAt(raise + yaw)} canvas={take("left")}>
            {on("left")}
          </Face>
          <Face part="outside" shade={shadeAt(raise + yaw)} canvas={take("outside")}>
            {on("outside")}
          </Face>
        </div>
      </div>
    </div>
  )
}
