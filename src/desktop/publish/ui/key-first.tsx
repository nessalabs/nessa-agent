import { useState, type ReactNode } from "react"
import { AccountKeyStep } from "../../account-key/ui/account-key-step"
import { useCloudSources } from "../../cloud"

export interface KeyFirst {
  readonly isAsking: boolean
  readonly start: () => void
  readonly step: ReactNode
}

export function useKeyFirst(gatewayId: string, send: () => void): KeyFirst {
  const { accountKey } = useCloudSources()
  const [isAsking, setIsAsking] = useState(false)
  return {
    isAsking,
    start: () => (accountKey ? setIsAsking(true) : send()),
    step: isAsking ? (
      <AccountKeyStep
        account={gatewayId}
        onEnd={(end) => {
          setIsAsking(false)
          if (end.kind === "ready") send()
        }}
      />
    ) : null,
  }
}
