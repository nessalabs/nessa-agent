import { type CSSProperties, useEffect, useRef, useState } from "react"
import { AgentMark } from "../../onboarding/ui/agent-mark"
import { signInName, type SignInAgent } from "../model/recovery"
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
  const light = Object.hasOwn(SIGN_IN_LIGHT, provider)
    ? SIGN_IN_LIGHT[provider]
    : PLAIN_LIGHT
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

type Rgb = readonly [number, number, number]

/** Each agent's light: the two shades it drifts between, and its tile's halo. */
type Light = { readonly tint: Rgb; readonly tint2: Rgb; readonly halo: string }

/** The light of an agent that has none of its own. */
const PLAIN_LIGHT: Light = {
  tint: [0.86, 0.87, 0.9],
  tint2: [0.52, 0.56, 0.66],
  halo: "#DCDEE614",
}

const SIGN_IN_LIGHT: Readonly<Record<string, Light>> = {
  claude: { tint: [0.851, 0.467, 0.341], tint2: [0.91, 0.64, 0.42], halo: "#D9775714" },
  codex: { tint: [0.478, 0.616, 1], tint2: [0.694, 0.655, 1], halo: "#7A9DFF14" },
  opencode: { tint: [0.86, 0.87, 0.9], tint2: [0.52, 0.56, 0.66], halo: "#DCDEE614" },
  kiro: { tint: [0.565, 0.275, 1], tint2: [0.76, 0.56, 1], halo: "#9046FF14" },
}
