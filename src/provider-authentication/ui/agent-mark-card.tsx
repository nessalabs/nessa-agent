import { useId, type CSSProperties, type ReactNode } from "react"
import { X } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { AgentMark } from "../../onboarding/ui/agent-mark"
import { SIGN_IN_LIGHT, PLAIN_LIGHT, type Light } from "../../agents/vendors/sign-in-art"
import { signInArt } from "../model/recovery"
import { SignInLight } from "./sign-in-light"
import "./agent-mark-card.css"

export function AgentMarkCard({
  agent,
  name,
  label,
  title,
  line,
  actions,
  children,
  className,
  onClose,
}: {
  agent: string
  name: string
  label?: string
  title: ReactNode
  line?: ReactNode
  actions: ReactNode
  children?: ReactNode
  className?: string
  onClose?: () => void
}) {
  const light = agentLight(agent)
  const titleId = useId()
  return (
    <div
      className={className ? `agent-mark-card ${className}` : "agent-mark-card"}
      role="group"
      aria-label={label}
      aria-labelledby={label === undefined ? titleId : undefined}
    >
      <SignInLight tint={light.tint} tint2={light.tint2} />
      <span
        className="agent-mark-card-mark"
        style={{ "--sign-in-halo": light.halo } as CSSProperties}
      >
        <AgentMark id={agent} name={name} />
      </span>
      <div className="agent-mark-card-body">
        <div className="agent-mark-card-text">
          <h3 id={titleId}>{title}</h3>
          {line}
        </div>
        <div className="agent-mark-card-actions">
          {actions}
          {onClose ? (
            <Button
              variant="plain"
              size="icon-sm"
              className="agent-mark-card-close"
              aria-label="Close"
              title="Close"
              onClick={onClose}
            >
              <X aria-hidden />
            </Button>
          ) : null}
        </div>
      </div>
      {children ? <div className="agent-mark-card-steps">{children}</div> : null}
    </div>
  )
}

function agentLight(agent: string): Light {
  const art = signInArt(agent)
  return art !== undefined && Object.hasOwn(SIGN_IN_LIGHT, art)
    ? SIGN_IN_LIGHT[art]
    : PLAIN_LIGHT
}
