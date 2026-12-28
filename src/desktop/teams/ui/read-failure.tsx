import "./teams.css"

export function ReadFailure({
  text,
  retry,
  action = "Try again",
  flush,
}: {
  text: string
  retry: () => void
  action?: string
  flush?: boolean
}) {
  return (
    <p className="teams-empty" role="status" data-flush={flush ? "" : undefined}>
      {text}{" "}
      <button type="button" className="teams-text-button" onClick={retry}>
        {action}
      </button>
    </p>
  )
}
