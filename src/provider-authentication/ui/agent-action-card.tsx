import type { ButtonHTMLAttributes, ReactNode } from "react"
import "./agent-action-card.css"

export function AgentActionCard({
  label,
  title,
  actions,
  children,
  className,
}: {
  label: string
  title: ReactNode
  actions?: ReactNode
  children?: ReactNode
  className?: string
}) {
  return (
    <div
      className={className ? `agent-action-card ${className}` : "agent-action-card"}
      role="group"
      aria-label={label}
    >
      <h3>{title}</h3>
      {actions ? <div className="agent-action-card-actions">{actions}</div> : null}
      {children}
    </div>
  )
}

export function AgentActionButton({
  quiet = false,
  className,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { quiet?: boolean }) {
  const classes = ["agent-action-card-button", quiet ? "is-quiet" : null, className]
  return <button type="button" className={classes.filter(Boolean).join(" ")} {...props} />
}
