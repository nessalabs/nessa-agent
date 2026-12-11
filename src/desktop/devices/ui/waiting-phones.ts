import { useContext, useEffect, useState } from "react"
import { useNow } from "../../../clock"
import { stillWaiting, type IntroducedPhone } from "../model/introduced-phones"
import { DevicesGatewayContext } from "./devices-context"

function usePushedPhones(): readonly IntroducedPhone[] {
  const gateway = useContext(DevicesGatewayContext)
  const [waiting, setWaiting] = useState<readonly IntroducedPhone[]>([])
  useEffect(() => gateway?.onWaiting(setWaiting), [gateway])
  return waiting
}

export function useWaitingPhoneCount(): number {
  const waiting = usePushedPhones()
  const now = useNow(1_000)
  return stillWaiting(waiting, now).length
}
