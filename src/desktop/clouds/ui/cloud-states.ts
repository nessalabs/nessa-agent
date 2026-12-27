import { useEffect, useState } from "react"
import type { Cloud as GatewayCloud } from "@nessa/client/internal"
import type { CloudState } from "../../devices/adapters/devices-gateway"
import { useAgent37Gateway, useBoatGateway } from "../../settings/ui/settings-wiring"
import type { Cloud } from "../model/clouds"

type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false
const registryMatchesGateway: Same<Cloud, GatewayCloud> = true
void registryMatchesGateway

export type CloudStates = { readonly [id in Cloud]?: CloudState | null }

type Reader = { readonly read: () => Promise<{ readonly state: CloudState }> } | undefined

export function useCloudStates(seen?: unknown): CloudStates {
  const readers: { readonly [id in Cloud]: Reader } = {
    boat: useBoatGateway(),
    agent37: useAgent37Gateway(),
  }
  const [states, setStates] = useState<CloudStates>({})
  const { boat, agent37 } = readers
  useEffect(() => {
    let live = true
    for (const [id, reader] of Object.entries({ boat, agent37 }) as [Cloud, Reader][]) {
      if (!reader) continue
      reader
        .read()
        .then(
          (status) => status.state,
          () => null,
        )
        .then((state) => {
          if (live) setStates((last) => ({ ...last, [id]: state }))
        })
    }
    return () => {
      live = false
    }
  }, [boat, agent37, seen])
  return states
}
