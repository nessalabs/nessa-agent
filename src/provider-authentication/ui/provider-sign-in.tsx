import { type CSSProperties, useEffect, useRef, useState } from "react"
import { AgentMark } from "../../onboarding/ui/agent-mark"
import { SIGN_IN_LIGHT, PLAIN_LIGHT, type Light } from "../../agents/vendors/sign-in-art"
import { signInArt, signInName, type SignInAgent } from "../model/recovery"
import { AgentActionButton } from "./agent-action-card"
import { SignInLight } from "./sign-in-light"
import "./provider-sign-in.css"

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
  canSignIn?: (provider: SignInAgent) => Promise<boolean>
  /** Sends the refused message again; absent when there is nothing to resend. */
  onRetry?: () => Promise<unknown>
}) {
  const [capability, setCapability] = useState<{
    check: typeof canSignIn
    action: typeof onSignIn
    provider: SignInAgent
    supported: boolean
  }>()
  const available =
    !!onSignIn &&
    (!canSignIn ||
      (capability?.check === canSignIn &&
        capability.action === onSignIn &&
        capability.provider === provider &&
        capability.supported))
  useEffect(() => {
    let current = true
    if (canSignIn)
      void canSignIn(provider).then(
        (supported) => {
          if (current)
            setCapability({ check: canSignIn, action: onSignIn, provider, supported })
        },
        () => {
          if (current)
            setCapability({
              check: canSignIn,
              action: onSignIn,
              provider,
              supported: false,
            })
        },
      )
    return () => {
      current = false
    }
  }, [canSignIn, onSignIn, provider])
  const inFlight = useRef(false)
  const [pending, setPending] = useState(false)
  const [failed, setFailed] = useState(false)
  const retrying = useRef(false)
  const [retryPending, setRetryPending] = useState(false)
  const name = signInName(provider)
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
  const light = signInLight(provider)
  return (
    <div
      className="provider-sign-in"
      role="group"
      aria-label={`Your ${name} login expired`}
    >
      <SignInLight tint={light.tint} tint2={light.tint2} />
      <span
        className="provider-sign-in-mark"
        style={{ "--sign-in-halo": light.halo } as CSSProperties}
      >
        <AgentMark id={provider} name={name} />
      </span>
      <div className="provider-sign-in-text">
        <h3>{`Your ${name} login expired`}</h3>
        {failed ? (
          <p role="status">Could not open sign-in. Try again.</p>
        ) : (
          <p>Sign in again, then try your message once more.</p>
        )}
      </div>
      <div className="provider-sign-in-actions">
        {onRetry ? (
          <AgentActionButton quiet disabled={retryPending} onClick={() => void retry()}>
            Try again
          </AgentActionButton>
        ) : null}
        <AgentActionButton
          data-action="sign-in"
          className="is-primary"
          disabled={pending || !available}
          title={!available ? "Sign-in is unavailable on this host" : undefined}
          onClick={() => void signIn()}
        >
          {`Sign in to ${name}`}
        </AgentActionButton>
      </div>
    </div>
  )
}

function signInLight(agent: SignInAgent): Light {
  const art = signInArt(agent)
  return art !== undefined && Object.hasOwn(SIGN_IN_LIGHT, art)
    ? SIGN_IN_LIGHT[art]
    : PLAIN_LIGHT
}
