import { DeviceFigure } from "@nessa-ui/react/device-figure"
import type { Cloud } from "../model/clouds"
import "./clouds.css"

export function CloudFigure({
  cloud,
  dimmed,
  className,
}: {
  cloud: Cloud | "aws"
  dimmed?: boolean
  className?: string
}) {
  switch (cloud) {
    case "boat":
      return <DeviceFigure kind="boat" afloat dimmed={dimmed} className={className} />
    case "agent37":
    case "aws":
      return (
        <span
          className={["cloud-mark", `cloud-mark-${cloud}`, className]
            .filter(Boolean)
            .join(" ")}
          data-dimmed={dimmed ? "" : undefined}
          data-cloud-mark={cloud}
          aria-hidden="true"
        />
      )
  }
}
