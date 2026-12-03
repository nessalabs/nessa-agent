import { useState } from "react"
import {
  peopleCount,
  type OwnerChoice,
  type TeamOwner,
  type TeamPerson,
} from "../model/owner"
import { peopleShown, shownOf } from "../model/team-tree"
import { MoveOwnerDialog } from "./move-owner-dialog"
import { OwnerMark, PersonMark } from "./team-marks"
import "./teams.css"

export function ProjectAccess({
  projectName,
  choices,
  people,
  complete = true,
  peopleRead = "read",
  onRetryPeople,
  onMove,
  refusal,
}: {
  projectName: string
  choices: readonly OwnerChoice[]
  people: readonly TeamPerson[]
  complete?: boolean
  peopleRead?: "read" | "reading" | "failed"
  onRetryPeople?: () => void
  onMove: (owner: TeamOwner) => Promise<void>
  refusal?: (error: unknown) => string
}) {
  const [picking, setPicking] = useState(false)
  const [allPeople, setAllPeople] = useState(false)
  const { shown, hidden } = shownOf(people, allPeople)
  const owner = choices.find((choice) => choice.current)
  if (!owner) return null
  const reach = complete ? people.length : Math.max(owner.people ?? 0, people.length)
  return (
    <div className="teams-access">
      <div className="teams-card" data-flat>
        <div className="teams-item">
          <span className="teams-row-text">
            <span className="teams-row-name">Owner</span>
          </span>
          <span className="teams-row-side teams-owner">
            <OwnerMark owner={owner.owner} name={owner.name} />
            <span className="teams-owner-name">{owner.name}</span>
            <button
              type="button"
              className="teams-text-button"
              onClick={() => setPicking(true)}
            >
              Change…
            </button>
          </span>
        </div>
      </div>
      <div className="teams-section">
        <div className="teams-section-head">
          <h3>Who can use it</h3>
          {peopleRead === "read" ? (
            <span className="teams-quiet">{peopleCount(reach)}</span>
          ) : null}
        </div>
        <div className="teams-card" data-flat>
          {peopleRead === "failed" ? (
            <p className="teams-empty" role="status">
              Who can use it couldn’t be read.{" "}
              {onRetryPeople ? (
                <button
                  type="button"
                  className="teams-text-button"
                  onClick={onRetryPeople}
                >
                  Try again
                </button>
              ) : null}
            </p>
          ) : null}
          {peopleRead !== "read"
            ? null
            : shown.map((person) => (
                <div key={person.principalId} className="teams-item">
                  <PersonMark id={person.principalId} name={person.name} />
                  <span className="teams-row-text">
                    <span className="teams-row-name">
                      {person.name}
                      {person.you ? <span className="teams-quiet"> (you)</span> : null}
                    </span>
                  </span>
                </div>
              ))}
          {peopleRead === "read" && people.length > peopleShown ? (
            <button
              type="button"
              className="teams-more"
              onClick={() => setAllPeople((all) => !all)}
            >
              {hidden > 0
                ? complete
                  ? `Show all ${peopleCount(people.length)}`
                  : `Show the first ${people.length}`
                : "Show fewer"}
            </button>
          ) : null}
          {complete || peopleRead !== "read" ? null : (
            <p className="teams-empty">
              {reach > people.length
                ? `${reach - people.length} more aren’t listed here.`
                : "Not everyone is listed here."}
            </p>
          )}
        </div>
      </div>
      <div className="teams-section">
        <div className="teams-section-head">
          <h3>Shared with</h3>
        </div>
        <div className="teams-card" data-flat>
          <p className="teams-empty">No one else</p>
        </div>
      </div>
      {picking ? (
        <MoveOwnerDialog
          workName={projectName}
          choices={choices}
          onMove={onMove}
          onMoved={() => setPicking(false)}
          onCancel={() => setPicking(false)}
          {...(refusal ? { refusal } : {})}
        />
      ) : null}
    </div>
  )
}
