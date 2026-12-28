import { useMemo, useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import type { TeamPerson } from "../model/owner"
import type { TeamChange } from "../model/team-page"
import type { Shown } from "../model/team-reads"
import { peoplePageSize, shownOf } from "../model/team-tree"
import { InvitesList, type InvitesController } from "./invites-section"
import { PersonActions, PersonNameField } from "./person-actions"
import { ReadFailure } from "./read-failure"
import { refusalText } from "./refusal-text"
import { PersonMark } from "./team-marks"
import { useTeamChanges, withNameSent } from "./use-team-changes"
import "./teams.css"

type PeopleFilter = "all" | "invited"

const emptyPeople: readonly TeamPerson[] = []

function countLabel(count: number, partial = false): string {
  const formatted = count.toLocaleString("en-US")
  return partial ? `${formatted}+` : formatted
}

export function PeoplePage({
  people,
  invites,
  onChange,
  placeAction,
  onPersonLimit,
}: {
  people: Shown<readonly TeamPerson[]>
  invites: InvitesController
  onChange: (change: TeamChange) => Promise<void>
  placeAction: (action: ReactNode) => ReactNode
  onPersonLimit?: (person: TeamPerson, anchor: HTMLElement) => void
}) {
  const [filter, setFilter] = useState<PeopleFilter>("all")
  const [query, setQuery] = useState("")
  const [limit, setLimit] = useState(peoplePageSize)
  const { state, dispatch, returnTo } = useTeamChanges({ onChange })
  const nameRef = useRef<HTMLInputElement>(null)

  const managed = invites.status === "managed"
  const activeFilter: PeopleFilter = !managed ? "all" : filter

  const listed = people.kind === "read" ? people.value : emptyPeople
  const allPeople = useMemo(() => withNameSent(listed, state), [listed, state])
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
      {managed
        ? placeAction(
            <Button
              ref={invites.inviteActionRef}
              variant="inverse"
              size="30"
              disabled={invites.sending}
              onClick={() =>
                invites.openInvite(trimmed.includes("@") ? trimmed : undefined)
              }
            >
              Invite…
            </Button>,
          )
        : null}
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
        {unmanagedLabel ? <span className="teams-quiet">{unmanagedLabel}</span> : null}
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

      {state.kind === "idle" && state.refusal ? (
        <p className="teams-refusal" role="status">
          {refusalText(state.refusal)}
        </p>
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
            {people.kind === "read" && people.stale ? (
              <ReadFailure
                text="People couldn’t be read again."
                retry={people.stale.retry}
              />
            ) : null}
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
                      {state.kind === "naming" &&
                      state.principalId === person.principalId ? (
                        <PersonNameField
                          fieldRef={nameRef}
                          draft={state.draft}
                          onEdit={(draft) => dispatch({ type: "edit", draft })}
                          onCommit={() => dispatch({ type: "commit" })}
                          onCancel={() => dispatch({ type: "cancel" })}
                        />
                      ) : (
                        <span className="teams-row-name">
                          {person.name}
                          {person.you ? (
                            <span className="teams-quiet"> (you)</span>
                          ) : null}
                        </span>
                      )}
                    </span>
                    <span className="teams-row-side">
                      {person.admin ? <span>Admin</span> : null}
                      <PersonActions
                        person={person}
                        disabled={state.kind !== "idle"}
                        onRename={(revision, trigger) => {
                          returnTo.current = trigger
                          dispatch({
                            type: "namePerson",
                            principalId: person.principalId,
                            revision,
                            name: person.displayName,
                          })
                        }}
                        {...(onPersonLimit
                          ? {
                              onLimit: (anchor: HTMLElement) =>
                                onPersonLimit(person, anchor),
                            }
                          : {})}
                        onClosed={() => {
                          nameRef.current?.focus()
                          nameRef.current?.select()
                        }}
                      />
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
