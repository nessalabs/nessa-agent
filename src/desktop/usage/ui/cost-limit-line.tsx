import type { LimitScope } from "../model/limits"
import "../../teams/ui/teams.css"
import "./usage.css"

export function costLimitWords(kind: LimitScope["kind"], name: string | undefined) {
  if (kind === "person") return "You reached your cost limit."
  return `${name ?? (kind === "team" ? "This team" : "This organization")} reached its cost limit.`
}

export function CostLimitLine({
  kind,
  name,
  onChange,
}: {
  kind: LimitScope["kind"]
  name?: string
  onChange?: () => void
}) {
  return (
    <p className="usage-stop" role="status" data-usage-stop={kind}>
      <span>{costLimitWords(kind, name)}</span>
      {onChange ? (
        <button type="button" className="teams-text-button" onClick={onChange}>
          Change limit
        </button>
      ) : null}
    </p>
  )
}
