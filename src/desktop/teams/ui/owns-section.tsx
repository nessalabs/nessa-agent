import { DesktopIcon } from "../../ui/icons"
import { countOf, type OwnedWork } from "../model/owner"
import "./teams.css"

export function OwnsSection({
  owned,
  onOpenWork,
}: {
  owned: readonly OwnedWork[]
  onOpenWork?: ((workId: string) => void) | undefined
}) {
  return (
    <div className="teams-section">
      <div className="teams-section-head">
        <h3>Owns</h3>
      </div>
      <div className="teams-card">
        {owned.length === 0 ? (
          <p className="teams-empty">Nothing yet</p>
        ) : (
          owned.map((work) => {
            const body = (
              <>
                <DesktopIcon name="folder" className="teams-item-icon" />
                <span className="teams-row-text">
                  <span className="teams-row-name">{work.name}</span>
                </span>
                <span className="teams-row-side">
                  <span>{countOf(work.chats, "chat")}</span>
                  {work.issues > 0 ? <span>{countOf(work.issues, "issue")}</span> : null}
                </span>
              </>
            )
            return onOpenWork ? (
              <button
                key={work.id}
                type="button"
                className="teams-item"
                onClick={() => onOpenWork(work.id)}
              >
                {body}
                <DesktopIcon name="chevronRight" className="teams-chevron" />
              </button>
            ) : (
              <div key={work.id} className="teams-item">
                {body}
              </div>
            )
          })
        )}
      </div>
    </div>
  )
}
