import { Dialog } from "@nessa-ui/react/dialog"
import type { DownloadRow, DownloadState } from "./browser-everyday"

const labels: Record<DownloadState, string> = {
  saving: "Saving",
  saved: "Saved",
  failed: "Failed",
  canceled: "Canceled",
}

export function DownloadList({
  rows,
  onClose,
  onOpen,
  onReveal,
  onClear,
  onClearAll,
}: {
  rows: readonly DownloadRow[]
  onClose: () => void
  onOpen: (id: string) => void
  onReveal: (id: string) => void
  onClear: (id: string) => void
  onClearAll: () => void
}) {
  return (
    <Dialog
      open
      size="sm"
      title="Downloads"
      className="workspace-browser-downloads"
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
    >
      {rows.length === 0 ? (
        <p className="workspace-browser-downloads-empty">No downloads</p>
      ) : null}
      <ul>
        {rows.map((row) => (
          <li key={row.id}>
            <span className="workspace-browser-download-name">
              <span>{row.name}</span>
              <span>{labels[row.state]}</span>
            </span>
            <span className="workspace-browser-download-actions">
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
            </span>
          </li>
        ))}
      </ul>
      {rows.length > 0 ? (
        <div className="workspace-browser-downloads-footer">
          <button type="button" onClick={onClearAll}>
            Clear all
          </button>
        </div>
      ) : null}
    </Dialog>
  )
}
