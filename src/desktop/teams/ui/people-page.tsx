import { useMemo, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import type { TeamPerson } from "../model/owner"
import type { Shown } from "../model/team-reads"
import { peoplePageSize, shownOf } from "../model/team-tree"
import { InvitesList, type InvitesController } from "./invites-section"
import { ReadFailure } from "./read-failure"
import { PersonMark } from "./team-marks"
import "./teams.css"

type PeopleFilter = "all" | "invited"

const emptyPeople: readonly TeamPerson[] = []

function countLabel(count: number, partial = false): string {
  const formatted = count.toLocaleString("en-US")
  return partial ? `${formatted}+` : formatted
}

function PersonRowActions({
  person,
  onLimit,
}: {
  person: TeamPerson
  onLimit: (anchor: HTMLElement) => void
}) {
  const limiting = useRef(false)
  const trigger = useRef<HTMLButtonElement>(null)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          ref={trigger}
          variant="plain"
          size="icon-sm"
          className="teams-person-actions"
          aria-label={`Actions for ${person.name}`}
        >
          <DesktopIcon name="moreHorizontal" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        onCloseAutoFocus={(event) => {
          if (!limiting.current) return
          limiting.current = false
          event.preventDefault()
        }}
      >
        <MenuItem
          data-close-immediately
          onSelect={() => {
            limiting.current = true
            if (trigger.current) onLimit(trigger.current)
          }}
        >
          Set cost limit…
        </MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function PeoplePage({
  people,
  invites,
  onPersonLimit,
}: {
  people: Shown<readonly TeamPerson[]>
  invites: InvitesController
  onPersonLimit?: (person: TeamPerson, anchor: HTMLElement) => void
}) {
  const [filter, setFilter] = useState<PeopleFilter>("all")
  const [query, setQuery] = useState("")
  const [limit, setLimit] = useState(peoplePageSize)

  const managed = invites.status === "managed"
  const activeFilter: PeopleFilter = !managed ? "all" : filter

  const allPeople = people.kind === "read" ? people.value : emptyPeople
  const needle = query.trim().toLowerCase()

  const filteredPeople = useMemo(() => {
    if (!needle) return allPeople
    return allPeople.filter(
      (person) =>
        person.name.toLowerCase().includes(needle) ||
        (person.displayName?.toLowerCase().includes(needle) ?? false),
    )
  }, [allPeople, needle])

  const { shown: shownPeople, hidden: remainingPeople } = shownOf(filteredPeople, limit)
  const trimmed = query.trim()

  const unmanagedLabel =
    invites.status === "unmanaged"
      ? invites.reason === "provider"
        ? "Managed by identity provider"
        : "Local gateway"
      : undefined

  return (
    <div className="teams-page" data-people-page="">
      <div className="teams-list-head">
        <SearchField
          size="sm"
          className="teams-people-search"
          placeholder="Find someone"
          aria-label="Find someone"
          value={query}
          onValueChange={(next) => {
            setQuery(next)
            setLimit(peoplePageSize)
          }}
        />
        {managed ? (
          <Button
            ref={invites.inviteActionRef}
            variant="inverse"
            size="30"
            shape="pill"
            disabled={invites.sending}
            onClick={() =>
              invites.openInvite(trimmed.includes("@") ? trimmed : undefined)
            }
          >
            Invite…
          </Button>
        ) : unmanagedLabel ? (
          <span className="teams-quiet">{unmanagedLabel}</span>
        ) : null}
      </div>

      {invites.status === "failed" && invites.retry ? (
        <div className="teams-section teams-people-list" data-team-invites="">
          <div className="teams-card">
            <ReadFailure text="Invites couldn’t be read." retry={invites.retry} />
          </div>
        </div>
      ) : null}

      {managed ? (
        <div className="teams-people-bar">
          <SegmentedControl
            aria-label="Filter people"
            value={activeFilter}
            onValueChange={(next) => {
              setFilter(next as PeopleFilter)
              setLimit(peoplePageSize)
            }}
          >
            <SegmentedControlOption value="all">
              All {people.kind === "read" ? countLabel(allPeople.length) : ""}
            </SegmentedControlOption>
            <SegmentedControlOption value="invited">
              {invites.stale
                ? "Invited"
                : `Invited ${countLabel(invites.invites.length, !invites.whole || invites.hasMore)}`}
            </SegmentedControlOption>
          </SegmentedControl>
        </div>
      ) : null}

      {activeFilter === "invited" ? (
        <div className="teams-section teams-people-list" data-team-invites="">
          {invites.refusal ? (
            <p className="teams-refusal" role="status">
              {invites.refusal}
            </p>
          ) : null}
          <InvitesList invites={invites} query={query} />
        </div>
      ) : (
        <div className="teams-section teams-people-list">
          <div className="teams-card">
            {people.kind === "failed" ? (
              <ReadFailure text="People couldn’t be read." retry={people.retry} />
            ) : people.kind === "reading" ? (
              <p className="teams-empty" role="status" />
            ) : shownPeople.length === 0 ? (
              <div className="teams-picker-empty">
                <p className="teams-empty">{needle ? "No match." : "Nobody yet."}</p>
                {needle && managed ? (
                  <Button
                    variant="tinted"
                    size="30"
                    shape="pill"
                    disabled={invites.sending}
                    onClick={() =>
                      invites.openInvite(trimmed.includes("@") ? trimmed : undefined)
                    }
                  >
                    {trimmed.includes("@") ? `Invite ${trimmed}…` : "Invite…"}
                  </Button>
                ) : null}
              </div>
            ) : (
              <>
                {shownPeople.map((person) => (
                  <div key={person.principalId} className="teams-item">
                    <PersonMark id={person.principalId} name={person.name} />
                    <span className="teams-row-text">
                      <span className="teams-row-name">
                        {person.name}
                        {person.you ? <span className="teams-quiet"> (you)</span> : null}
                      </span>
                    </span>
                    <span className="teams-row-side">
                      {person.admin ? <span>Admin</span> : null}
                      {onPersonLimit ? (
                        <PersonRowActions
                          person={person}
                          onLimit={(anchor) => onPersonLimit(person, anchor)}
                        />
                      ) : null}
                    </span>
                  </div>
                ))}
                {remainingPeople > 0 ? (
                  <button
                    type="button"
                    className="teams-more"
                    onClick={() => setLimit((was) => was + peoplePageSize)}
                  >
                    Show {Math.min(peoplePageSize, remainingPeople)} more
                  </button>
                ) : null}
              </>
            )}
          </div>
        </div>
      )}

      {invites.dialog}
    </div>
  )
}
