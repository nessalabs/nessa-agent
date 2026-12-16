/**
 * "Add device › Organization": join a hosted organization gateway by
 * signing in with the identity provider it names
 * (`docs/state/services/auth/auth-hosted-sign-in.md`). The person types the
 * gateway's address; the window reads which provider it uses, opens that
 * provider in the person's browser, takes the answer back on its return
 * address (`../adapters/hosted-return.ts`), exchanges the code with its
 * PKCE verifier, and adds the gateway with the provider's tokens as its
 * credential. Those tokens are only ever sent to that gateway.
 */
import { Button } from "@nessa-ui/react/button"
import { PageHeader } from "@nessa-ui/react/page-header"
import { HostedSignIn } from "@nessa/client"
import { useEffect, useRef, useState } from "react"
import { useClock } from "../../../clock"
import { attempts } from "./attempts"
import { BackButton } from "./back-button"
import { hostedCredential } from "../../workspace/adapters/gateway/hosted-credential"
import type { GatewayRegistryPort } from "../../workspace/application/gateway-registry"
import { normalizeGatewayUrl } from "../../workspace/model/gateway-id"
import type { HostedReturn, HostedReturnPort } from "../adapters/hosted-return"

type Step =
  | { readonly kind: "address" }
  | { readonly kind: "checking" }
  | { readonly kind: "ready"; readonly signIn: HostedSignIn; readonly provider: string }
  | { readonly kind: "waiting"; readonly provider: string; readonly url?: string }
  | { readonly kind: "adding" }

/**
 * Plain address (`team.example.com`), URL (`https://team.example.com`), or
 * invite link (`https://team.example.com/invite/…`, `…/join?token=…`) as the
 * gateway's https (or loopback http) origin, or `undefined`.
 */
export function organizationOrigin(typed: string): string | undefined {
  const text = typed.trim()
  if (text === "") return undefined
  let url: URL
  try {
    url = new URL(/^[a-z]+:\/\//i.test(text) ? text : `https://${text}`)
  } catch {
    return undefined
  }
  if (url.username !== "" || url.password !== "") return undefined
  const wsProtocol =
    url.protocol === "https:" || url.protocol === "wss:"
      ? "wss:"
      : url.protocol === "http:" || url.protocol === "ws:"
        ? "ws:"
        : undefined
  if (wsProtocol === undefined) return undefined
  const kept = normalizeGatewayUrl(`${wsProtocol}//${url.host}/`)
  if (kept === null) return undefined
  const origin = new URL(kept)
  origin.protocol = origin.protocol === "wss:" ? "https:" : "http:"
  return origin.origin
}

/** The socket address the registry keeps for a gateway at `origin`. */
export function socketUrl(origin: string): string {
  return origin.replace(/^https:/, "wss:").replace(/^http:/, "ws:") + "/"
}

export interface AddOrganizationProps {
  registry: GatewayRegistryPort | undefined
  hostedReturn: HostedReturnPort
  openInBrowser: (url: string) => void
  /** The address to start from, when the page that opens this one knows it. */
  address?: string
  /** Optional back action; omitted when hosted inside a dialog with its own close button. */
  onBack?: () => void
  onDone: (gatewayId?: string) => void
  /** Compact embedded mode (e.g. inside a dialog or first-launch cover) without full-page padding. */
  embedded?: boolean
}

export function AddOrganization({
  registry,
  hostedReturn,
  openInBrowser,
  address: given = "",
  onBack,
  onDone,
  embedded = false,
}: AddOrganizationProps) {
  const now = useClock()
  const [address, setAddress] = useState(given)
  const [step, setStep] = useState<Step>({ kind: "address" })
  const [message, setMessage] = useState("")
  const pending = useRef<HostedReturn | undefined>(undefined)
  const [tracker] = useState(attempts)
  useEffect(
    () => () => {
      tracker.end()
      pending.current?.cancel()
    },
    [tracker],
  )

  async function check() {
    const origin = organizationOrigin(address)
    if (!origin) {
      setMessage(
        "Enter the organization's address or invite link, such as team.example.com.",
      )
      return
    }
    const attempt = tracker.begin()
    setMessage("")
    setStep({ kind: "checking" })
    try {
      const signIn = await attempt.step(HostedSignIn.forGateway(origin, { now }))
      if (!signIn) {
        setStep({ kind: "address" })
        setMessage(
          "That gateway does not sign people in with an organization. Add it as a gateway instead.",
        )
        return
      }
      setStep({ kind: "ready", signIn, provider: new URL(signIn.descriptor.issuer).host })
    } catch {
      if (!attempt.live()) return
      setStep({ kind: "address" })
      setMessage("Nessa could not reach that gateway. Check the address and try again.")
    }
  }

  async function signIn(signIn: HostedSignIn, provider: string) {
    if (!registry) return
    const attempt = tracker.begin()
    setMessage("")
    setStep({ kind: "waiting", provider })
    pending.current?.cancel()
    pending.current = undefined
    try {
      const back = await attempt.step(hostedReturn(), (late) => late.cancel())
      pending.current = back
      await attempt.step(
        signIn.verifyRedirect(back.redirectUri, { probe: back.probeRedirect }),
      )
      const { url, request } = await attempt.step(signIn.authorization(back.redirectUri))
      setStep({ kind: "waiting", provider, url })
      openInBrowser(url)
      const answered = await attempt.step(back.wait(request.state))
      pending.current = undefined
      const tokens = await attempt.step(signIn.complete(request, answered))
      setStep({ kind: "adding" })
      const added = await attempt.step(
        registry.add({
          label: new URL(signIn.origin).hostname,
          url: socketUrl(signIn.origin),
          credential: hostedCredential(tokens),
          wanted: attempt.live,
        }),
      )
      onDone(added?.gatewayId)
    } catch (error) {
      if (!attempt.live()) return
      pending.current?.cancel()
      pending.current = undefined
      setStep({ kind: "ready", signIn, provider })
      setMessage(
        error instanceof Error && error.message !== "cancelled"
          ? error.message
          : "Sign-in was cancelled.",
      )
    }
  }

  function cancel() {
    tracker.end()
    pending.current?.cancel()
    pending.current = undefined
    setStep({ kind: "address" })
  }

  return (
    <div
      className={embedded ? "devices-add-embedded" : "devices-page devices-add-page"}
      data-devices-page="add-organization"
      data-organization-step={step.kind}
    >
      {onBack ? <BackButton onBack={onBack} /> : null}
      {!embedded ? (
        <div className="devices-heading">
          <PageHeader title="Join an organization" />
          <p className="devices-muted">
            Your organization decides who can use its gateway and who is an admin.
          </p>
        </div>
      ) : null}
      {(step.kind === "address" || step.kind === "checking") && (
        <form
          className={embedded ? "devices-card devices-card-embedded" : "devices-card"}
          onSubmit={(event) => {
            event.preventDefault()
            void check()
          }}
        >
          <label className="devices-gateway-field">
            Organization address or invite link
            <input
              className="devices-gateway-input"
              value={address}
              placeholder="team.example.com or invite link"
              autoComplete="off"
              spellCheck={false}
              autoFocus
              disabled={step.kind === "checking"}
              onChange={(event) => setAddress(event.target.value)}
              data-organization-address
            />
          </label>
          <div className="devices-actions">
            <Button type="submit" disabled={step.kind === "checking" || !address.trim()}>
              {step.kind === "checking" ? "Checking…" : "Continue"}
            </Button>
          </div>
        </form>
      )}
      {step.kind === "ready" && (
        <div className="devices-card">
          <p>
            {new URL(step.signIn.origin).host} signs people in with {step.provider}.
          </p>
          <div className="devices-actions">
            <Button
              onClick={() => void signIn(step.signIn, step.provider)}
              data-organization-action="sign-in"
            >
              Sign in with {step.provider}
            </Button>
            <Button variant="ghost" onClick={cancel}>
              Use another address
            </Button>
          </div>
        </div>
      )}
      {step.kind === "waiting" && (
        <div className="devices-card">
          <p>Finish signing in with {step.provider} in your browser.</p>
          <div className="devices-actions">
            {step.url !== undefined && (
              <Button
                variant="ghost"
                data-organization-action="open-provider"
                onClick={() => step.url !== undefined && openInBrowser(step.url)}
              >
                Open the sign-in page
              </Button>
            )}
            <Button variant="ghost" onClick={cancel}>
              Cancel
            </Button>
          </div>
        </div>
      )}
      {step.kind === "adding" && (
        <div className="devices-card">
          <p>Signed in. Adding the gateway…</p>
        </div>
      )}
      {message && (
        <p className="devices-muted" role="status" data-organization-message>
          {message}
        </p>
      )}
    </div>
  )
}
