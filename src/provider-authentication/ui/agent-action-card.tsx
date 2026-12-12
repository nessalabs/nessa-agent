import type { ButtonHTMLAttributes } from "react"
import "./agent-action-card.css"

export function AgentActionButton({
  quiet = false,
  className,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { quiet?: boolean }) {
  const classes = ["agent-action-card-button", quiet ? "is-quiet" : null, className]
  return <button type="button" className={classes.filter(Boolean).join(" ")} {...props} />
}
