import type { ComponentProps } from "react"

import "./skeleton.css"

const joined = (base: string, extra: string | undefined) =>
  extra ? `${base} ${extra}` : base

export function Skeleton({ className, ...rest }: ComponentProps<"div">) {
  return <div aria-hidden {...rest} className={joined("desktop-skeleton", className)} />
}

export function SkeletonBar({ className, ...rest }: ComponentProps<"span">) {
  return <span {...rest} className={joined("desktop-skeleton-bar", className)} />
}
