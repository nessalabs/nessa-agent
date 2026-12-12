import { useId, type CSSProperties, type ReactNode } from "react"
import { AgentMark } from "../../onboarding/ui/agent-mark"
import { SIGN_IN_LIGHT, PLAIN_LIGHT, type Light } from "../../agents/vendors/sign-in-art"
import { signInArt } from "../model/recovery"
import { SignInLight } from "./sign-in-light"
import "./agent-mark-card.css"

/**
 * The card an agent asks for something with: its mark on its own light, a
 * short title, an optional line under it, and its actions. Sign-in recovery
 * and a missing agent both use it, so every agent asks the same way.
 */
export function AgentMarkCard({
  agent,
  name,
  label,
  title,
  line,
  actions,
  className,
}: {
  agent: string
  name: string
  /** The card's accessible name; without one, its title names it. */
  label?: string
  title: ReactNode
  line?: ReactNode
  actions: ReactNode
  className?: string
}) {
  const light = agentLight(agent)
  const titleId = useId()
  return (
    <div
      className={["agent-mark-card", line ? null : "is-short", className]
        .filter(Boolean)
        .join(" ")}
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
      <div className="agent-mark-card-text">
        <h3 id={titleId}>{title}</h3>
        {line}
      </div>
      <div className="agent-mark-card-actions">{actions}</div>
    </div>
  )
}

function agentLight(agent: string): Light {
  const art = signInArt(agent)
  return art !== undefined && Object.hasOwn(SIGN_IN_LIGHT, art)
    ? SIGN_IN_LIGHT[art]
    : PLAIN_LIGHT
}
