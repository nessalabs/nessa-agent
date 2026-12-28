import type { CSSProperties, ReactNode } from "react"
import type { PictureSize } from "../application/ports"
import { hasHomeButton, isTablet, type Phone } from "../model/phones"

const upright = {
  phone: { width: 1_206, height: 2_622 },
  tablet: { width: 1_668, height: 2_420 },
}

export function PhoneBody({
  phone,
  size,
  children,
}: {
  phone: Phone | undefined
  size?: PictureSize
  children?: ReactNode
}) {
  const kind =
    phone && isTablet(phone)
      ? "tablet"
      : phone && hasHomeButton(phone)
        ? "button"
        : "phone"
  const { width, height } = size ?? upright[kind === "tablet" ? "tablet" : "phone"]
  const style: CSSProperties & Record<`--${string}`, number> = {
    "--phone-width": width,
    "--phone-height": height,
    "--phone-short": Math.min(width, height),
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
