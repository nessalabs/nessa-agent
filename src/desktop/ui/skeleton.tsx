import type { ComponentProps } from "react"

import "./skeleton.css"

export function SkeletonBar({ className, ...rest }: ComponentProps<"span">) {
  return (
    <span
      {...rest}
      className={className ? `desktop-skeleton-bar ${className}` : "desktop-skeleton-bar"}
    />
  )
}
