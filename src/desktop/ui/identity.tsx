import type { ReactNode } from "react"
import { DesktopIcon } from "./icons"
import { tooltip, type TooltipAttributes } from "./tooltip"
import "./identity.css"

export function IdentityButton({
  product,
  back = false,
  label,
  shortcut,
  onClick,
}: {
  product: string
  back?: boolean
  label: string
  shortcut?: string
  onClick: () => void
}) {
  const hint: TooltipAttributes | Record<string, never> = shortcut
    ? tooltip("Settings", { shortcut })
    : {}
  return (
    <button
      type="button"
      className="desktop-identity-button"
      data-back={back || undefined}
      aria-label={label}
      {...hint}
      onClick={onClick}
    >
      {back ? <DesktopIcon name="chevronLeft" className="desktop-identity-back" /> : null}
      <span className="desktop-identity-words">
        <b>nessa</b> <span>{product}</span>
      </span>
    </button>
  )
}

export function IdentityRow({
  as: Element = "footer",
  className,
  mark = "studio",
  children,
}: {
  as?: "footer" | "div"
  className?: string
  mark?: "studio" | "none" | ReactNode
  children: ReactNode
}) {
  return (
    <Element className={className ? `desktop-identity ${className}` : "desktop-identity"}>
      {mark === "studio" || mark === "none" ? (
        <span className="desktop-identity-mark" aria-hidden="true">
          {mark === "studio" ? <span className="desktop-mark" /> : null}
        </span>
      ) : (
        <span className="desktop-identity-mark">{mark}</span>
      )}
      {children}
    </Element>
  )
}
