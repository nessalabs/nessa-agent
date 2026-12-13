import { useState, type ReactNode } from "react"
import { peopleCount, type TeamPerson } from "../model/owner"
import type { Shown } from "../model/team-reads"
import { peoplePageSize, peopleShown, shownOf } from "../model/team-tree"
import { PersonMark } from "./team-marks"
import "./teams.css"

export interface PeopleList {
  readonly people: readonly TeamPerson[]
  readonly complete: boolean
}

export function PeopleSection({
  title,
  people,
  total,
  empty,
  action,
  flat,
  side,
  nameOf,
}: {
  title: string
  people: Shown<PeopleList>
  total?: number
  empty: string
  action?: ReactNode
  flat?: boolean
  side?: (person: TeamPerson) => ReactNode
  nameOf?: (person: TeamPerson) => ReactNode
}) {
  const [limit, setLimit] = useState(peopleShown)
  const listed = people.kind === "read" ? people.value : undefined
  const { shown, hidden } = shownOf(listed?.people ?? [], limit)
  const reach = listed
    ? listed.complete
      ? listed.people.length
      : Math.max(total ?? 0, listed.people.length)
    : undefined
  return (
    <div className="teams-section">
      <div className="teams-section-head">
        <h3>{title}</h3>
        {action ??
          (reach === undefined ? null : (
            <span className="teams-quiet">{peopleCount(reach)}</span>
          ))}
      </div>
      <div className="teams-card" {...(flat ? { "data-flat": "" } : {})}>
        {people.kind === "failed" ? (
          <p className="teams-empty" role="status">
            {title} couldn’t be read.{" "}
            <button type="button" className="teams-text-button" onClick={people.retry}>
              Try again
            </button>
          </p>
        ) : null}
        {listed && listed.people.length === 0 ? (
          <p className="teams-empty">{empty}</p>
        ) : null}
        {shown.map((person) => (
          <div key={person.principalId} className="teams-item">
            <PersonMark id={person.principalId} name={person.name} />
            <span className="teams-row-text">
              {nameOf?.(person) ?? (
                <span className="teams-row-name">
                  {person.name}
                  {person.you ? <span className="teams-quiet"> (you)</span> : null}
                </span>
              )}
            </span>
            {side ? <span className="teams-row-side">{side(person)}</span> : null}
          </div>
        ))}
        {listed && listed.people.length > peopleShown ? (
          <button
            type="button"
            className="teams-more"
            onClick={() =>
              setLimit((was) => (hidden > 0 ? was + peoplePageSize : peopleShown))
            }
          >
            {hidden > 0
              ? hidden <= peoplePageSize
                ? listed.complete
                  ? `Show all ${peopleCount(listed.people.length)}`
                  : `Show the first ${listed.people.length}`
                : `Show ${peoplePageSize} more`
              : "Show fewer"}
          </button>
        ) : null}
        {listed && !listed.complete && reach !== undefined ? (
          <p className="teams-empty">
            {reach > listed.people.length
              ? `${reach - listed.people.length} more aren’t listed here.`
              : "Not everyone is listed here."}
          </p>
        ) : null}
      </div>
    </div>
  )
}
