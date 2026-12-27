import type { HTMLAttributes, ReactNode, Ref } from "react"
import "./list-row.css"

export function ListRow({
  as: Element = "div",
  ref,
  leading,
  title,
  marker,
  meta,
  description,
  trailing,
  selected = false,
  unread = false,
  disabled,
  className,
  children,
  ...props
}: Omit<HTMLAttributes<HTMLElement>, "title"> & {
  as?: "div" | "button"
  ref?: Ref<HTMLElement>
  leading?: ReactNode
  title: ReactNode
  marker?: ReactNode
  meta?: ReactNode
  description?: ReactNode
  trailing?: ReactNode
  selected?: boolean
  unread?: boolean
  disabled?: boolean
  children?: ReactNode
}) {
  const classes = className ? `desktop-list-row ${className}` : "desktop-list-row"
  const parts = (
    <>
      {leading ? <span className="desktop-list-row-leading">{leading}</span> : null}
      <span className="desktop-list-row-title">
        {marker}
        <span className="desktop-list-row-label">{title}</span>
      </span>
      {meta ? <span className="desktop-list-row-meta">{meta}</span> : null}
      {description ? (
        <span className="desktop-list-row-description">{description}</span>
      ) : null}
      {trailing ? <span className="desktop-list-row-trailing">{trailing}</span> : null}
      {children}
    </>
  )
  const state = {
    "data-selected": selected || undefined,
    "data-unread": unread || undefined,
  }
  return Element === "button" ? (
    <button
      type="button"
      ref={ref as Ref<HTMLButtonElement>}
      className={classes}
      disabled={disabled}
      {...state}
      {...props}
    >
      {parts}
    </button>
  ) : (
    <div ref={ref as Ref<HTMLDivElement>} className={classes} {...state} {...props}>
      {parts}
    </div>
  )
}
