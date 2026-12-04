import { useMemo, useState } from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { DesktopIcon } from "../../ui/icons"
import { peopleCount, countOf } from "../model/owner"
import { findTeams, initiallyOpen, visibleRows, type TeamTree } from "../model/team-tree"
import { TeamMark } from "./team-marks"
import "./teams.css"

export function TeamsList({
  tree,
  ownedCounts,
  onOpen,
  onNewTeam,
  refusal,
}: {
  tree: TeamTree
  ownedCounts?: ReadonlyMap<string, number>
  onOpen: (teamId: string) => void
  onNewTeam?: () => void
  refusal?: string | undefined
}) {
  const [query, setQuery] = useState("")
  const [open, setOpen] = useState<ReadonlySet<string>>(() => initiallyOpen(tree))
  const rows = useMemo(() => visibleRows(tree, open), [tree, open])
  const found = useMemo(() => findTeams(tree, query), [tree, query])
  const searching = query.trim() !== ""
  const toggle = (id: string) =>
    setOpen((was) => {
      const next = new Set(was)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return next
    })
  const side = (id: string, members: number) => {
    const owned = ownedCounts?.get(id) ?? 0
    return (
      <span className="teams-row-side">
        {owned > 0 ? (
          <span className="teams-row-owned">{countOf(owned, "project")}</span>
        ) : null}
        <span>{peopleCount(members)}</span>
      </span>
    )
  }
  return (
    <div className="teams-list">
      <div className="teams-list-head">
        <SearchField
          size="sm"
          className="teams-find"
          placeholder="Find a team"
          aria-label="Find a team"
          value={query}
          onValueChange={setQuery}
        />
        {onNewTeam ? (
          <button type="button" className="teams-text-button" onClick={onNewTeam}>
            New team…
          </button>
        ) : null}
      </div>
      <p className="teams-refusal" role="status">
        {refusal ?? null}
      </p>
      <div
        className="teams-card"
        role={searching && found.length === 0 ? undefined : "list"}
        aria-label="Teams"
      >
        {searching ? (
          found.length > 0 ? (
            found.map(({ team, above }) => (
              <div key={team.id} className="teams-row" role="listitem">
                <button
                  type="button"
                  className="teams-row-main"
                  onClick={() => onOpen(team.id)}
                >
                  <TeamMark name={team.name} />
                  <span className="teams-row-text">
                    <span className="teams-row-name">{team.name}</span>
                    {above.length > 0 ? (
                      <span className="teams-row-detail">{above.join(" › ")}</span>
                    ) : null}
                  </span>
                  {side(team.id, team.memberCount)}
                </button>
              </div>
            ))
          ) : (
            <p className="teams-empty">No team called that</p>
          )
        ) : (
          rows.map((row) => (
            <div
              key={row.team.id}
              className="teams-row"
              role="listitem"
              aria-level={row.depth + 1}
            >
              {Array.from({ length: row.depth }, (_, at) => (
                <span key={at} className="teams-guide" aria-hidden="true" />
              ))}
              {row.inside > 0 ? (
                <button
                  type="button"
                  className="teams-disclosure"
                  data-open={row.open || undefined}
                  aria-expanded={row.open}
                  aria-label={`Teams inside ${row.team.name}`}
                  onClick={() => toggle(row.team.id)}
                >
                  <DesktopIcon name="chevronRight" />
                </button>
              ) : (
                <span className="teams-disclosure" aria-hidden="true" />
              )}
              <button
                type="button"
                className="teams-row-main"
                onClick={() => onOpen(row.team.id)}
              >
                <TeamMark name={row.team.name} />
                <span className="teams-row-text">
                  <span className="teams-row-name">{row.team.name}</span>
                  {row.inside > 0 && !row.open ? (
                    <span className="teams-row-detail">
                      {countOf(row.inside, "team")} inside
                    </span>
                  ) : null}
                </span>
                {side(row.team.id, row.team.memberCount)}
              </button>
            </div>
          ))
        )}
      </div>
    </div>
  )
}
