import { useState, type ReactNode } from "react"
import { AccountKeyStep } from "../../account-key/ui/account-key-step"
import { CloudSourcesOf, useCloudSources } from "../../cloud"

export const waitingForKey = "Waiting for your key…"

export interface KeyFirst {
  readonly isAsking: boolean
  readonly start: () => void
  readonly step: ReactNode
}

export function useKeyFirst(gatewayId: string, send: () => void): KeyFirst {
  const cloud = useCloudSources()
  const there = cloud.on ? cloud.on(gatewayId) : cloud
  const [isAsking, setIsAsking] = useState(false)
  return {
    isAsking,
    start: () => (there?.accountKey ? setIsAsking(true) : send()),
    step: isAsking ? (
      <CloudSourcesOf sources={there}>
        <AccountKeyStep
          account={gatewayId}
          onEnd={(end) => {
            setIsAsking(false)
            if (end.kind === "ready") send()
          }}
        />
      </CloudSourcesOf>
    ) : null,
  }
}
