import { useState, type ReactNode } from "react"
import type { OwnerChoice, TeamOwner } from "../model/owner"
import type { Shown } from "../model/team-reads"
import { DesktopIcon } from "../../ui/icons"
import { MoveOwnerDialog } from "./move-owner-dialog"
import { PeopleSection, type PeopleList } from "./people-section"
import { OwnerMark } from "./team-marks"
import "./teams.css"

export function ProjectAccess({
  projectName,
  choices,
  people,
  onMove,
  refusal,
  shared,
}: {
  projectName: string
  choices: readonly OwnerChoice[]
  people: Shown<PeopleList>
  onMove: (owner: TeamOwner) => Promise<void>
  refusal?: (error: unknown) => string
  shared?: ReactNode
}) {
  const [picking, setPicking] = useState(false)
  const owner = choices.find((choice) => choice.current)
  if (!owner) return null
  return (
    <div className="teams-access">
      <div className="teams-card" data-flat>
        <div className="teams-item">
          <span className="teams-row-text">
            <span className="teams-row-name">Owner</span>
          </span>
          <button
            type="button"
            className="teams-owner-button"
            aria-label={`Owner: ${owner.name}. Change owner`}
            onClick={() => setPicking(true)}
          >
            <OwnerMark owner={owner.owner} name={owner.name} />
            <span className="teams-owner-name">{owner.name}</span>
            <DesktopIcon name="chevronRight" size={12} />
          </button>
        </div>
      </div>
      <PeopleSection
        key={`${owner.owner.kind}:${owner.owner.id}`}
        title="Who can use it"
        people={people}
        total={owner.people}
        empty="Nobody yet"
        flat
      />
      {shared ?? (
        <div className="teams-section">
          <div className="teams-section-head">
            <h3>Shared with</h3>
          </div>
          <div className="teams-card" data-flat>
            <p className="teams-empty">No one else</p>
          </div>
        </div>
      )}
      {picking ? (
        <MoveOwnerDialog
          workName={projectName}
          choices={{ kind: "read", value: choices }}
          onMove={onMove}
          onMoved={() => setPicking(false)}
          onCancel={() => setPicking(false)}
          {...(refusal ? { refusal } : {})}
        />
      ) : null}
    </div>
  )
}
