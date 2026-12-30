import type { ComponentProps } from "react"
import { useKeptClear } from "../../../ui/clear-places"

export function DecisionDock({ className, ...props }: ComponentProps<"div">) {
  return (
    <div
      {...props}
      ref={useKeptClear()}
      className={className ? `decision-pill-dock ${className}` : "decision-pill-dock"}
    />
  )
}
