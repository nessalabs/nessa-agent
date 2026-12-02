import { useEffect, useRef, useState } from "react"
import { SIGN_IN_AGENTS, type SignInAgent } from "../model/recovery"
import { AgentActionButton, AgentActionCard } from "./agent-action-card"

/**
 * The agent's login expired, so its turn was refused and not retried. Sign in
 * opens the agent's own login, an external flow that does not dismiss the
 * card; Try again sends the refused message once more, and a new message is
 * what retires the card.
 */
export function ProviderSignInCard({
  provider,
  onSignIn,
  canSignIn,
  onRetry,
}: {
  provider: SignInAgent
  onSignIn?: (provider: SignInAgent) => Promise<void>
  canSignIn?: () => Promise<boolean>
  /** Sends the refused message again; absent when there is nothing to resend. */
  onRetry?: () => Promise<unknown>
}) {
  const [capability, setCapability] = useState<{
    check: typeof canSignIn
    action: typeof onSignIn
    supported: boolean
  }>()
  const available =
    !!onSignIn &&
    (!canSignIn ||
      (capability?.check === canSignIn &&
        capability.action === onSignIn &&
        capability.supported))
  useEffect(() => {
    let current = true
    if (canSignIn)
      void canSignIn().then(
        (supported) => {
          if (current) setCapability({ check: canSignIn, action: onSignIn, supported })
        },
        () => {
          if (current)
            setCapability({ check: canSignIn, action: onSignIn, supported: false })
        },
      )
    return () => {
      current = false
    }
  }, [canSignIn, onSignIn])
  const inFlight = useRef(false)
  const [pending, setPending] = useState(false)
  const [failed, setFailed] = useState(false)
  const retrying = useRef(false)
  const [retryPending, setRetryPending] = useState(false)
  const { name, command } = SIGN_IN_AGENTS[provider]
  const signIn = async () => {
    if (!available || inFlight.current) return
    inFlight.current = true
    setPending(true)
    setFailed(false)
    try {
      if (!onSignIn) throw new Error("Provider login unavailable")
      await onSignIn(provider)
    } catch {
      setFailed(true)
    } finally {
      inFlight.current = false
      setPending(false)
    }
  }
  const retry = async () => {
    if (!onRetry || retrying.current) return
    retrying.current = true
    setRetryPending(true)
    try {
      await onRetry()
    } finally {
      retrying.current = false
      setRetryPending(false)
    }
  }
  return (
    <AgentActionCard
      className="provider-sign-in"
      label={`Your ${name} login expired`}
      title={`Your ${name} login expired`}
      actions={
        <>
          <AgentActionButton
            disabled={pending || !available}
            title={!available ? "Sign-in is unavailable on this host" : undefined}
            onClick={() => void signIn()}
          >
            {`Sign in to ${name}`}
          </AgentActionButton>
          {onRetry ? (
            <AgentActionButton quiet disabled={retryPending} onClick={() => void retry()}>
              Try again
            </AgentActionButton>
          ) : null}
        </>
      }
    >
      {failed ? (
        <p role="status">Could not open sign-in. Try again.</p>
      ) : (
        <p>
          Or run <code>{command}</code> where it runs.
        </p>
      )}
    </AgentActionCard>
  )
}
