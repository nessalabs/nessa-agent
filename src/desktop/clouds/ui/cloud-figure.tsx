/**
 * A cloud's picture: Boat's boat on its water, Agent37's mark, AWS's mark.
 * The marks are drawn in the text colour, so they follow the light or dark
 * theme. AWS is not one of the `clouds` (it sets up a team gateway, not
 * cloud boxes), so it is named here beside them.
 */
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
