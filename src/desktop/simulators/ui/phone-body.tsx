import type { CSSProperties, ReactNode } from "react"
import type { PictureSize } from "../application/ports"
import { hasHomeButton, isTablet, shapeOf, type Phone } from "../model/phones"

const isLying = (roll: number) => Math.abs(roll) % 180 === 90

export function PhoneBody({
  phone,
  size,
  roll = 0,
  children,
}: {
  phone: Phone | undefined
  size?: PictureSize
  roll?: number
  children?: ReactNode
}) {
  const kind =
    phone && isTablet(phone)
      ? "tablet"
      : phone && hasHomeButton(phone)
        ? "button"
        : "phone"
  const { width, height } = size ?? shapeOf(phone)
  const style: CSSProperties & Record<`--${string}`, number | string> = {
    "--phone-width": width,
    "--phone-height": height,
    "--phone-short": Math.min(width, height),
    "--phone-lying": isLying(roll) ? 1 : 0,
    "--phone-roll": `${roll}deg`,
  }
  return (
    <div className="phone-stage">
      <div
        className="phone-body"
        data-kind={kind}
        data-lying={width > height || undefined}
        style={style}
      >
        <div className="phone-glass">
          <div className="phone-screen">{children}</div>
        </div>
      </div>
    </div>
  )
}

export function Upright({ roll, children }: { roll: number; children: ReactNode }) {
  return (
    <div
      className="phone-upright"
      data-lying={isLying(roll) || undefined}
      style={{ rotate: `${-roll}deg` }}
    >
      {children}
    </div>
  )
}
