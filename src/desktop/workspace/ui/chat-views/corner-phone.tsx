import type { ComponentProps } from "react"
import { SmallPhone } from "../../../simulators/ui/small-phone"
import { CornerView } from "./corner-view"

type Phone = Omit<ComponentProps<typeof SmallPhone>, "children">
type Frame = Omit<ComponentProps<typeof CornerView>, "isShown" | "size" | "children">

export function CornerPhone({ here, phoneId, agentUse, ...frame }: Phone & Frame) {
  return (
    <SmallPhone here={here} phoneId={phoneId} agentUse={agentUse}>
      {({ picture, isShown, size }) => (
        <CornerView {...frame} isShown={isShown} size={size}>
          {picture}
        </CornerView>
      )}
    </SmallPhone>
  )
}
