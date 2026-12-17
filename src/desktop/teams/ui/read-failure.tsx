import "./teams.css"

export function ReadFailure({
  text,
  retry,
  flush,
}: {
  text: string
  retry: () => void
  flush?: boolean
}) {
  return (
    <p className="teams-empty" role="status" data-flush={flush ? "" : undefined}>
      {text}{" "}
      <button type="button" className="teams-text-button" onClick={retry}>
        Try again
      </button>
    </p>
  )
}
