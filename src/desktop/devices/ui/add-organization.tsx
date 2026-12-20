import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { HostedSignIn } from "@nessa/client"
import { useEffect, useId, useReducer, useRef, useState, type ReactNode } from "react"
import { useClock } from "../../../clock"
import { DesktopIcon } from "../../ui/icons"
import { attempts } from "./attempts"
import { BackButton } from "./back-button"
import { JoinArt } from "./join-art"
import { hostedCredential } from "../../workspace/adapters/gateway/hosted-credential"
import type { GatewayRegistryPort } from "../../workspace/application/gateway-registry"
import { normalizeGatewayUrl } from "../../workspace/model/gateway-id"
import type { HostedReturn, HostedReturnPort } from "../adapters/hosted-return"
import {
  joinCanGoBack,
  joinStart,
  joinStep,
  type JoinNotice,
  type JoinStep,
} from "../model/join-organization"
import "./join-organization.css"

export function organizationOrigin(typed: string): string | undefined {
  const text = typed.trim()
  if (text === "" || /\s/.test(text)) return undefined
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

export type AddOrganizationSurface = "dialog" | "cover" | "page"

export interface AddOrganizationProps {
  registry: GatewayRegistryPort | undefined
  hostedReturn: HostedReturnPort
  openInBrowser: (url: string) => void
  address?: string
  onBack?: () => void
  onDone: (gatewayId?: string) => void
  surface: AddOrganizationSurface
}

function noticeText(notice: JoinNotice): string {
  switch (notice.kind) {
    case "invalid":
      return "That isn’t an invite link or an organization’s address."
    case "notOrganization":
      return "That address doesn’t sign people in with an organization. Add it as a gateway instead."
    case "unreachable":
      return "Nessa couldn’t reach that address. Check it and try again."
    case "failed":
      return notice.reason ?? "Sign-in was cancelled."
  }
}

function failureReason(error: unknown): string | undefined {
  return error instanceof Error && error.message !== "cancelled"
    ? error.message
    : undefined
}

export function AddOrganization({
  registry,
  hostedReturn,
  openInBrowser,
  address: given = "",
  onBack,
  onDone,
  surface,
}: AddOrganizationProps) {
  const titleId = useId()
  const card = useRef<HTMLElement>(null)
  const now = useClock()
  const [address, setAddress] = useState(given)
  const [state, dispatch] = useReducer(
    joinStep<HostedSignIn>,
    undefined,
    joinStart<HostedSignIn>,
  )
  const pending = useRef<HostedReturn | undefined>(undefined)
  const [tracker] = useState(attempts)
  const { step, notice } = state
  useEffect(
    () => () => {
      tracker.end()
      pending.current?.cancel()
    },
    [tracker],
  )

  const placed = useRef(false)
  useEffect(() => {
    const section = card.current
    if (!section) return
    const focused = section.ownerDocument.activeElement
    const lost = focused === null || focused === section.ownerDocument.body
    if (placed.current && !lost && !section.contains(focused)) return
    placed.current = true
    const target =
      section.querySelector<HTMLElement>(
        '[data-organization-address], [data-organization-action="sign-in"]',
      ) ?? section.querySelector<HTMLElement>(".organization-card-title")
    target?.focus()
  }, [step.kind])

  function letGo() {
    tracker.end()
    pending.current?.cancel()
    pending.current = undefined
  }

  async function check() {
    const origin = organizationOrigin(address)
    if (!origin) {
      dispatch({ type: "invalid" })
      return
    }
    const attempt = tracker.begin()
    dispatch({ type: "check" })
    try {
      const signIn = await attempt.step(HostedSignIn.forGateway(origin, { now }))
      if (!signIn) {
        dispatch({ type: "notOrganization" })
        return
      }
      dispatch({
        type: "found",
        signIn,
        organization: new URL(signIn.origin).host,
        provider: new URL(signIn.descriptor.issuer).host,
      })
    } catch {
      if (attempt.live()) dispatch({ type: "unreachable" })
    }
  }

  async function signIn(signIn: HostedSignIn) {
    if (!registry) return
    const attempt = tracker.begin()
    dispatch({ type: "signIn" })
    pending.current?.cancel()
    pending.current = undefined
    try {
      const back = await attempt.step(hostedReturn(), (late) => late.cancel())
      pending.current = back
      await attempt.step(
        signIn.verifyRedirect(back.redirectUri, { probe: back.probeRedirect }),
      )
      const { url, request } = await attempt.step(signIn.authorization(back.redirectUri))
      dispatch({ type: "opened", url })
      openInBrowser(url)
      const answered = await attempt.step(back.wait(request.state))
      pending.current = undefined
      const tokens = await attempt.step(signIn.complete(request, answered))
      dispatch({ type: "signedIn" })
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
      dispatch({ type: "failed", reason: failureReason(error) })
    }
  }

  function back() {
    if (joinCanGoBack(step)) {
      letGo()
      dispatch({ type: "back" })
    } else onBack?.()
  }

  const stepBack = joinCanGoBack(step)
  const first = step.kind === "address"
  const leavesCard = surface === "cover" && onBack !== undefined && first
  const showBack = stepBack || leavesCard
  const pageBack = surface === "page" && onBack !== undefined && first

  return (
    <div
      className="organization-join"
      data-surface-kind={surface}
      data-devices-page="add-organization"
      data-organization-step={step.kind}
    >
      {pageBack ? <BackButton onBack={onBack} /> : null}
      <section className="organization-card" aria-labelledby={titleId} ref={card}>
        <div className="organization-card-art">
          <JoinArt />
        </div>
        {showBack ? (
          <Button
            variant="plain"
            size="icon"
            press="scale"
            className="organization-card-back"
            aria-label="Back"
            data-organization-action="back"
            onClick={back}
          >
            <DesktopIcon name="chevronLeft" size={18} />
          </Button>
        ) : null}
        <div className="organization-card-content">
          <StepView
            titleId={titleId}
            invalid={notice?.kind === "invalid"}
            step={step}
            address={address}
            onAddress={(value) => {
              setAddress(value)
              dispatch({ type: "edited" })
            }}
            onCheck={() => void check()}
            onSignIn={(chosen) => void signIn(chosen)}
            onReopen={(url) => openInBrowser(url)}
          />
          <div className="organization-card-notice-line" role="status">
            {notice ? (
              <p className="organization-card-notice" data-organization-message>
                {noticeText(notice)}
              </p>
            ) : null}
          </div>
        </div>
      </section>
    </div>
  )
}

function Title({ id, children }: { id: string; children: ReactNode }) {
  return (
    <h2 className="organization-card-title" id={id} tabIndex={-1}>
      {children}
    </h2>
  )
}

function Spinner() {
  return <span className="organization-card-spinner" aria-hidden="true" />
}

function StepView({
  titleId,
  invalid,
  step,
  address,
  onAddress,
  onCheck,
  onSignIn,
  onReopen,
}: {
  titleId: string
  invalid: boolean
  step: JoinStep<HostedSignIn>
  address: string
  onAddress: (value: string) => void
  onCheck: () => void
  onSignIn: (signIn: HostedSignIn) => void
  onReopen: (url: string) => void
}) {
  switch (step.kind) {
    case "address":
    case "checking": {
      const checking = step.kind === "checking"
      const filled = address.trim() !== ""
      return (
        <form
          className="organization-card-step"
          onSubmit={(event) => {
            event.preventDefault()
            if (!checking) onCheck()
          }}
        >
          <Title id={titleId}>Join an organization</Title>
          <div className="organization-card-field" data-filled={filled || undefined}>
            <Input
              className="organization-card-input"
              value={address}
              aria-label="Invite link or address"
              placeholder="Invite link or address"
              autoComplete="off"
              spellCheck={false}
              readOnly={checking}
              aria-invalid={invalid || undefined}
              onChange={(event) => onAddress(event.target.value)}
              data-organization-address
            />
            <Button
              type="submit"
              size="30"
              press="scale"
              variant={filled ? "default" : "plain"}
              className="organization-card-join"
              disabled={!filled}
              aria-busy={checking || undefined}
              data-organization-action="check"
            >
              {checking ? <Spinner /> : null}
              <span
                className="organization-card-join-label"
                data-hidden={checking || undefined}
              >
                Join
              </span>
            </Button>
          </div>
        </form>
      )
    }
    case "ready":
      return (
        <div className="organization-card-step">
          <Title id={titleId}>Join {step.organization}</Title>
          <Button
            className="organization-card-primary"
            press="scale"
            onClick={() => onSignIn(step.signIn)}
            data-organization-action="sign-in"
          >
            Sign in with {step.provider}
          </Button>
        </div>
      )
    case "waiting":
      return (
        <div className="organization-card-step">
          <Spinner />
          <Title id={titleId}>Continue in your browser</Title>
          {step.url !== undefined ? (
            <Button
              variant="plain"
              size="28"
              press="scale"
              data-organization-action="open-provider"
              onClick={() => step.url !== undefined && onReopen(step.url)}
            >
              Open the sign-in page again
            </Button>
          ) : null}
        </div>
      )
    case "adding":
      return (
        <div className="organization-card-step">
          <Spinner />
          <Title id={titleId}>Signing in to {step.organization}</Title>
        </div>
      )
  }
}
