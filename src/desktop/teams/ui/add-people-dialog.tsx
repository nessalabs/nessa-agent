import { useMemo, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { CheckboxList } from "@nessa-ui/react/checkbox-list"
import { Dialog } from "@nessa-ui/react/dialog"
import { SearchField } from "@nessa-ui/react/search-field"
import type { TeamPerson } from "../model/owner"
import type { UnmanagedReason } from "../model/team-invites"
import type { Shown } from "../model/team-reads"
import { peoplePageSize, shownOf } from "../model/team-tree"
import type { PeopleList } from "./people-section"
import { ReadFailure } from "./read-failure"
import "./teams.css"

export type AddPeopleInvite =
  | { readonly status: "managed"; readonly onInvite: (email?: string) => void }
  | {
      readonly status: "unmanaged"
      readonly reason: UnmanagedReason
      readonly onJoinOrganization?: () => void
    }

function unmanagedInviteText(reason: UnmanagedReason): string {
  switch (reason) {
    case "local":
      return "This gateway has no sign-in for other people. Connect a team gateway to invite them."
    case "provider":
      return "People come from your identity provider. Add them there."
  }
}

export function AddPeopleDialog({
  teamName,
  people,
  everyone,
  picks,
  sending,
  onPick,
  onAdd,
  onCancel,
  invite,
}: {
  teamName: string
  people: Shown<PeopleList>
  everyone: Shown<readonly TeamPerson[]>
  picks: readonly string[]
  sending: boolean
  onPick: (membershipIds: readonly string[]) => void
  onAdd: () => void
  onCancel: () => void
  invite?: AddPeopleInvite
}) {
  const [query, setQuery] = useState("")
  const [limit, setLimit] = useState(peoplePageSize)
  const failed =
    everyone.kind === "failed" ? everyone : people.kind === "failed" ? people : undefined
  const outside = useMemo(
    () =>
      everyone.kind === "read" && people.kind === "read"
        ? everyone.value.filter(
            (person) =>
              person.membershipId !== undefined &&
              !people.value.people.some(
                (each) => each.membershipId === person.membershipId,
              ),
          )
        : undefined,
    [everyone, people],
  )
  const needle = query.trim().toLowerCase()
  const matched = useMemo(() => {
    if (!outside) return undefined
    if (!needle) return outside
    return outside.filter(
      (person) =>
        person.name.toLowerCase().includes(needle) ||
        (person.displayName?.toLowerCase().includes(needle) ?? false),
    )
  }, [outside, needle])
  const paged = matched ? shownOf(matched, limit) : undefined
  const visible = paged?.shown
  const remaining = paged?.hidden ?? 0
  const trimmed = query.trim()

  const handleVisiblePick = (visiblePicks: readonly string[]) => {
    const visibleIds = new Set(
      (visible ?? []).map((person) => person.membershipId ?? person.principalId),
    )
    const kept = picks.filter((id) => !visibleIds.has(id))
    onPick([...kept, ...visiblePicks])
  }

  return (
    <Dialog
      open
      size="md"
      title={`Add people to ${teamName}`}
      className="teams-dialog"
      onOpenChange={(open) => {
        if (!open && !sending) onCancel()
      }}
      footer={
        <div className="teams-dialog-foot">
          {invite?.status === "managed" && visible && visible.length > 0 ? (
            <button
              type="button"
              className="teams-text-button"
              disabled={sending}
              onClick={() => invite.onInvite(trimmed.includes("@") ? trimmed : undefined)}
            >
              Invite…
            </button>
          ) : (
            <span />
          )}
          <div className="teams-dialog-actions">
            <Button
              variant="tinted"
              size="30"
              shape="pill"
              disabled={sending}
              onClick={onCancel}
            >
              Cancel
            </Button>
            <Button
              variant="inverse"
              size="30"
              shape="pill"
              disabled={picks.length === 0 || sending}
              onClick={onAdd}
            >
              Add
            </Button>
          </div>
        </div>
      }
    >
      {failed ? (
        <ReadFailure text="People couldn’t be read." retry={failed.retry} />
      ) : matched === undefined || visible === undefined ? (
        <p className="settings-empty-line" role="status" />
      ) : (
        <div className="teams-picker">
          {outside && outside.length > 0 ? (
            <SearchField
              size="sm"
              className="teams-picker-search"
              placeholder="Find someone"
              aria-label="Find someone"
              value={query}
              onValueChange={(next) => {
                setQuery(next)
                setLimit(peoplePageSize)
              }}
            />
          ) : null}
          {visible.length === 0 ? (
            <div className="teams-picker-empty">
              <div className="teams-picker-empty-text" role="status">
                <p className="teams-empty">
                  {needle ? "No match." : "Everyone is already in this team."}
                </p>
                {invite?.status === "unmanaged" ? (
                  <p className="teams-picker-note">
                    {unmanagedInviteText(invite.reason)}
                  </p>
                ) : null}
              </div>
              {invite?.status === "managed" ? (
                <Button
                  variant="tinted"
                  size="30"
                  shape="pill"
                  disabled={sending}
                  onClick={() =>
                    invite.onInvite(trimmed.includes("@") ? trimmed : undefined)
                  }
                >
                  {trimmed.includes("@") ? `Invite ${trimmed}…` : "Invite someone…"}
                </Button>
              ) : invite?.status === "unmanaged" &&
                invite.reason === "local" &&
                invite.onJoinOrganization ? (
                <Button
                  variant="tinted"
                  size="30"
                  shape="pill"
                  disabled={sending}
                  data-join-organization=""
                  onClick={invite.onJoinOrganization}
                >
                  Join an organization
                </Button>
              ) : null}
            </div>
          ) : (
            <>
              <CheckboxList
                className="teams-picker-list"
                aria-label="People"
                value={picks.filter((id) =>
                  visible.some(
                    (person) => (person.membershipId ?? person.principalId) === id,
                  ),
                )}
                disabled={sending}
                count={false}
                onValueChange={handleVisiblePick}
                emptyMessage="Everyone is already in this team."
                options={visible.map((person) => ({
                  value: person.membershipId ?? person.principalId,
                  label: person.you ? `${person.name} (you)` : person.name,
                }))}
              />
              {remaining > 0 ? (
                <button
                  type="button"
                  className="teams-more"
                  onClick={() => setLimit((was) => was + peoplePageSize)}
                >
                  Show {Math.min(peoplePageSize, remaining)} more
                </button>
              ) : null}
            </>
          )}
        </div>
      )}
    </Dialog>
  )
}
