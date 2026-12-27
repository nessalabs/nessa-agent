import { ChevronLeft, X } from "lucide-react"

export function SetupChrome({
  onBack,
  onClose,
}: {
  onBack?: () => void
  onClose?: () => void
}) {
  return (
    <div className="nessa-setup-chrome" data-tauri-drag-region>
      <div className="nessa-setup-corner">
        {onBack ? (
          <button
            type="button"
            aria-label="Back"
            onClick={onBack}
            className="nessa-setup-control nessa-setup-back"
          >
            <ChevronLeft aria-hidden className="nessa-setup-glyph" />
          </button>
        ) : null}
      </div>
      <div className="nessa-setup-corner">
        {onClose ? (
          <button
            type="button"
            aria-label="Close setup"
            onClick={onClose}
            className="nessa-setup-control"
          >
            <X aria-hidden className="nessa-setup-glyph" />
          </button>
        ) : null}
      </div>
    </div>
  )
}
