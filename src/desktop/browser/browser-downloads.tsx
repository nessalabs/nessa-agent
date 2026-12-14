import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { IconButton } from "../ui/icon-button"
import { ListRow } from "../ui/list-row"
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
      <div className="workspace-browser-download-list">
        {rows.map((row) => (
          <ListRow
            key={row.id}
            className="workspace-browser-download"
            data-inert={row.canOpen ? undefined : true}
            data-failed={row.state === "failed" || undefined}
            role={row.canOpen ? "button" : undefined}
            tabIndex={row.canOpen ? 0 : undefined}
            aria-label={row.canOpen ? `Open ${row.name}` : undefined}
            onClick={row.canOpen ? () => onOpen(row.id) : undefined}
            onKeyDown={
              row.canOpen
                ? (event) => {
                    if (event.key !== "Enter" && event.key !== " ") return
                    event.preventDefault()
                    onOpen(row.id)
                  }
                : undefined
            }
            title={row.name}
            description={labels[row.state]}
            trailing={
              <span className="workspace-browser-download-actions">
                {row.canOpen ? (
                  <IconButton
                    icon="folder"
                    size="sm"
                    label="Show in folder"
                    onClick={(event) => {
                      event.stopPropagation()
                      onReveal(row.id)
                    }}
                  />
                ) : null}
                <IconButton
                  icon="close"
                  size="sm"
                  label="Clear"
                  onClick={(event) => {
                    event.stopPropagation()
                    onClear(row.id)
                  }}
                />
              </span>
            }
          />
        ))}
      </div>
      {rows.length > 0 ? (
        <div className="workspace-browser-downloads-footer">
          <Button variant="tinted" size="30" onClick={onClearAll}>
            Clear all
          </Button>
        </div>
      ) : null}
    </Dialog>
  )
}
