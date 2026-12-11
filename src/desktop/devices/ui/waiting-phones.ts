/**
 * The phones waiting for the owner's Allow, as the gateway last pushed them
 * (`DevicesGateway.onWaiting`, the window's one reader of `pairing.waiting`),
 * less those whose request has passed its deadline on the window's clock.
 */
import { useContext, useEffect, useState } from "react"
import { useNow } from "../../../clock"
import { stillWaiting, type IntroducedPhone } from "../model/introduced-phones"
import { DevicesGatewayContext } from "./devices-context"

/** The latest pushed snapshot, as it was pushed; `[]` until one comes. */
function usePushedPhones(): readonly IntroducedPhone[] {
  const gateway = useContext(DevicesGatewayContext)
  const [waiting, setWaiting] = useState<readonly IntroducedPhone[]>([])
  useEffect(() => gateway?.onWaiting(setWaiting), [gateway])
  return waiting
}

/** How many phones are waiting now (`[NINTRO-010|test|devices-row-badge]`). */
export function useWaitingPhoneCount(): number {
  const waiting = usePushedPhones()
  const now = useNow(1_000)
  return stillWaiting(waiting, now).length
}
