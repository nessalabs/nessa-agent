import "./teams.css"

export function ReadFailure({ text, retry }: { text: string; retry: () => void }) {
  return (
    <p className="teams-empty" role="status">
      {text}{" "}
      <button type="button" className="teams-text-button" onClick={retry}>
        Try again
      </button>
    </p>
  )
}
