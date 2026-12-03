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

const retry = "That didn't go through. Try again."

export function ProjectAccess({
  projectName,
  choices,
  people,
  onMove,
  refusal = () => retry,
}: {
  projectName: string
  choices: readonly OwnerChoice[]
  people: readonly TeamPerson[]
  onMove: (owner: TeamOwner) => Promise<void>
  refusal?: (error: unknown) => string
}) {
  const [phase, setPhase] = useState<"idle" | "picking" | "sending" | "failed">("idle")
  const [why, setWhy] = useState(retry)
  const [allPeople, setAllPeople] = useState(false)
  const { shown, hidden } = shownOf(people, allPeople)
  const owner = choices.find((choice) => choice.current)
  if (!owner) return null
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
              onClick={() => setPhase("picking")}
            >
              Change…
            </button>
          </span>
        </div>
      </div>
      <div className="teams-section">
        <div className="teams-section-head">
          <h3>Who can use it</h3>
          <span className="teams-quiet">{peopleCount(people.length)}</span>
        </div>
        <div className="teams-card" data-flat>
          {shown.map((person) => (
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
          {people.length > peopleShown ? (
            <button
              type="button"
              className="teams-more"
              onClick={() => setAllPeople((all) => !all)}
            >
              {hidden > 0 ? `Show all ${peopleCount(people.length)}` : "Show fewer"}
            </button>
          ) : null}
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
      <p className="teams-refusal" role="status">
        {phase === "failed" ? why : null}
      </p>
      {phase === "picking" || phase === "sending" ? (
        <MoveOwnerDialog
          workName={projectName}
          choices={choices}
          sending={phase === "sending"}
          onCancel={() => setPhase("idle")}
          onMove={(target) => {
            setPhase("sending")
            onMove(target).then(
              () => setPhase("idle"),
              (error: unknown) => {
                setWhy(refusal(error))
                setPhase("failed")
              },
            )
          }}
        />
      ) : null}
    </div>
  )
}
