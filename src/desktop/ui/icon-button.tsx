import {
  forwardRef,
  type ButtonHTMLAttributes,
  type ComponentProps,
  type ElementType,
  type ReactElement,
} from "react"
import { DesktopIcon, type DesktopIconRole } from "./icons"
import type { TooltipSide } from "../model/tooltip-placement"
import { tooltip } from "./tooltip"
import "./icon-button.css"

export type IconButtonSize = "xs" | "tab" | "sm" | "md" | "lg"
export type IconButtonShape = "rounded" | "pill"
export type IconButtonTone = "muted" | "faint" | "ink"

export const IconButton = forwardRef<
  HTMLButtonElement,
  Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> & {
    icon: DesktopIconRole | ReactElement
    label: string
    shortcut?: string
    size?: IconButtonSize
    shape?: IconButtonShape
    tone?: IconButtonTone
    tooltipSide?: TooltipSide
    as?: ElementType<ComponentProps<"button">>
  }
>(function IconButton(
  {
    icon,
    label,
    shortcut,
    size = "md",
    shape = "rounded",
    tone = "muted",
    tooltipSide,
    as: Element = "button",
    className,
    ...props
  },
  ref,
) {
  return (
    <Element
      ref={ref}
      type="button"
      className={className ? `desktop-icon-button ${className}` : "desktop-icon-button"}
      data-size={size}
      data-shape={shape}
      data-tone={tone}
      aria-label={shortcut ? `${label} (${shortcut})` : label}
      {...tooltip(label, { shortcut, side: tooltipSide })}
      {...props}
    >
      {typeof icon === "string" ? <DesktopIcon name={icon} /> : icon}
    </Element>
  )
})
