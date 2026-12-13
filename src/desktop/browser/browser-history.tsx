import type { Visit } from "./browser-everyday"

export function HistoryList({
  visits,
  omitted,
  active,
  onPick,
}: {
  visits: readonly Visit[]
  omitted: number
  active: number
  onPick: (url: string) => void
}) {
  if (visits.length === 0) return null
  return (
    <ul className="workspace-browser-history" role="listbox">
      {visits.map((visit, index) => (
        <li key={visit.url} role="option" aria-selected={index === active}>
          <button type="button" onClick={() => onPick(visit.url)}>
            {visit.title || visit.url}
            {visit.title ? <span>{visit.url}</span> : null}
          </button>
        </li>
      ))}
      {omitted > 0 ? <li>{omitted} older</li> : null}
    </ul>
  )
}
