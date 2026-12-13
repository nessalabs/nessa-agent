import type { DownloadRow, DownloadState } from "./browser-everyday"

const labels: Record<DownloadState, string> = {
  saving: "Saving",
  saved: "Saved",
  failed: "Failed",
  canceled: "Canceled",
}

export function DownloadList({
  rows,
  onOpen,
  onReveal,
  onClear,
  onClearAll,
}: {
  rows: readonly DownloadRow[]
  onOpen: (id: string) => void
  onReveal: (id: string) => void
  onClear: (id: string) => void
  onClearAll: () => void
}) {
  return (
    <div className="workspace-browser-downloads">
      {rows.length === 0 ? <p>No downloads</p> : null}
      <ul>
        {rows.map((row) => (
          <li key={row.id}>
            <span>{row.name}</span>
            <span>{labels[row.state]}</span>
            {row.canOpen ? (
              <button type="button" onClick={() => onOpen(row.id)}>
                Open
              </button>
            ) : null}
            {row.canOpen ? (
              <button type="button" onClick={() => onReveal(row.id)}>
                Show in folder
              </button>
            ) : null}
            <button type="button" onClick={() => onClear(row.id)}>
              Clear
            </button>
          </li>
        ))}
      </ul>
      {rows.length > 0 ? (
        <button type="button" onClick={onClearAll}>
          Clear all
        </button>
      ) : null}
    </div>
  )
}
