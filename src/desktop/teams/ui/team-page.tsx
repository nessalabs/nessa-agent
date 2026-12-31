import { useEffect, useRef, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import { DesktopIcon } from "../../ui/icons"
import { IconButton } from "../../ui/icon-button"
import type { OwnedWork, TeamPerson } from "../model/owner"
import type { TeamChange } from "../model/team-page"
import type { Shown } from "../model/team-reads"
import { childrenOf, pathOf, type TeamTree } from "../model/team-tree"
import { AddPeopleDialog, type AddPeopleInvite } from "./add-people-dialog"
import { DeleteTeamDialog } from "./delete-team-dialog"
import { MoveIntoDialog } from "./move-into-dialog"
import { refusalText } from "./refusal-text"
import { OwnsSection } from "./owns-section"
import { PeopleSection, type PeopleList } from "./people-section"
import { PersonActions, PersonNameField } from "./person-actions"
import { TeamMark } from "./team-marks"
import { useTeamChanges, withNameSent } from "./use-team-changes"
import "./teams.css"
import { composing } from "../../../dom/composing"

type TeamPageProps = {
  tree: TeamTree
  teamId: string
  people: Shown<PeopleList>
  owned: readonly OwnedWork[]
  onOpenTeam: (teamId: string | undefined) => void
  onOpenWork?: (workId: string) => void
  onMoveWork?: (workId: string) => void
  everyone: Shown<readonly TeamPerson[]>
  onChange: (change: TeamChange) => Promise<void>
  startRenaming?: boolean
  profiles?: ReactNode
  costLimit?: ReactNode
  modelKeys?: ReactNode
  onPersonLimit?: (person: TeamPerson, anchor: HTMLElement) => void
  onAddingPeople?: () => void
  addPeopleInvite?: AddPeopleInvite
}

export function TeamPage(props: TeamPageProps) {
  return <OneTeamPage key={props.teamId} {...props} />
}

function OneTeamPage({
  tree,
  teamId,
  people,
  owned,
  onOpenTeam,
  onOpenWork,
  onMoveWork,
  everyone,
  onChange,
  startRenaming,
  profiles,
  costLimit,
  modelKeys,
  onPersonLimit,
  onAddingPeople,
  addPeopleInvite,
}: TeamPageProps) {
  const team = tree.byId.get(teamId)
  const menuRef = useRef<HTMLButtonElement>(null)
  const { state, stateRef, dispatch, returnTo } = useTeamChanges({
    onChange,
    restingFocus: menuRef,
    ...(startRenaming && team ? { renaming: team.name } : {}),
  })
  const renameRef = useRef<HTMLInputElement>(null)
  const nameRef = useRef<HTMLInputElement>(null)
  const renameOnOpen = useRef(startRenaming)
  useEffect(() => {
    if (!renameOnOpen.current) return
    renameRef.current?.focus()
    renameRef.current?.select()
  }, [])

  if (!team) return null
  const above = pathOf(tree, teamId).slice(0, -1)
  const inside = childrenOf(tree, teamId)
  const sending = state.kind === "sending"
  const commit = () =>
    dispatch({ type: "commit", currentName: team.name, currentParent: team.parentId })

  return (
    <div className="teams-page">
      <header className="teams-head">
        <nav className="teams-crumb" aria-label="Where this group sits">
          <button type="button" onClick={() => onOpenTeam(undefined)}>
            Groups
          </button>
          {above.slice(1).map((each) => (
            <span key={each.groupId} className="teams-crumb-step">
              <DesktopIcon name="chevronRight" />
              <button type="button" onClick={() => onOpenTeam(each.groupId)}>
                {each.name}
              </button>
            </span>
          ))}
          <span className="teams-crumb-step" data-here="">
            <DesktopIcon name="chevronRight" />
            {state.kind === "renaming" ? (
              <input
                ref={renameRef}
                className="teams-rename"
                aria-label="Group name"
                value={state.draft}
                onChange={(event) =>
                  dispatch({ type: "edit", draft: event.target.value })
                }
                onBlur={() => {
                  if (document.hasFocus()) commit()
                }}
                onKeyDown={(event) => {
                  if (composing(event)) return
                  if (event.key === "Enter") commit()
                  if (event.key === "Escape") {
                    event.preventDefault()
                    dispatch({ type: "cancel" })
                  }
                }}
              />
            ) : (
              <h2 className="teams-title">
                {state.kind === "sending" && state.change.kind === "rename"
                  ? state.change.name
                  : team.name}
              </h2>
            )}
          </span>
        </nav>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              ref={menuRef}
              variant="plain"
              size="icon-sm"
              aria-label="Group actions"
              disabled={sending}
            >
              <DesktopIcon name="moreHorizontal" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent
            align="end"
            onCloseAutoFocus={(event) => {
              if (stateRef.current.kind === "idle") return
              event.preventDefault()
              renameRef.current?.focus()
              renameRef.current?.select()
            }}
          >
            <MenuItem
              data-close-immediately
              onSelect={() => dispatch({ type: "rename", name: team.name })}
            >
              Rename
            </MenuItem>
            <MenuItem data-close-immediately onSelect={() => dispatch({ type: "move" })}>
              Move into another group…
            </MenuItem>
            <MenuSeparator />
            <MenuItem
              data-close-immediately
              onSelect={() => dispatch({ type: "delete" })}
            >
              Delete group…
            </MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </header>
      <p className="teams-refusal" role="status">
        {state.kind === "idle" && state.refusal ? refusalText(state.refusal) : null}
      </p>

      <PeopleSection
        title="People"
        people={
          people.kind === "read"
            ? {
                ...people,
                value: {
                  ...people.value,
                  people: withNameSent(people.value.people, state),
                },
              }
            : people
        }
        empty="Nobody yet"
        action={
          <IconButton
            icon="add"
            label="Add people"
            size="sm"
            tone="muted"
            disabled={sending}
            onClick={() => {
              onAddingPeople?.()
              dispatch({ type: "addPeople" })
            }}
          />
        }
        nameOf={(person) => {
          if (state.kind === "naming" && state.principalId === person.principalId)
            return (
              <PersonNameField
                fieldRef={nameRef}
                draft={state.draft}
                onEdit={(draft) => dispatch({ type: "edit", draft })}
                onCommit={commit}
                onCancel={() => dispatch({ type: "cancel" })}
              />
            )
          return undefined
        }}
        side={(person) => (
          <>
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
              onRemove={(membershipId) => dispatch({ type: "remove", membershipId })}
              {...(onPersonLimit
                ? { onLimit: (anchor: HTMLElement) => onPersonLimit(person, anchor) }
                : {})}
              onClosed={() => {
                nameRef.current?.focus()
                nameRef.current?.select()
              }}
            />
          </>
        )}
      />

      {costLimit}

      {modelKeys}

      {profiles}

      {inside.length > 0 ? (
        <div className="teams-section">
          <div className="teams-section-head">
            <h3>Groups inside</h3>
          </div>
          <div className="teams-card">
            {inside.map((child) => (
              <button
                key={child.groupId}
                type="button"
                className="teams-item"
                onClick={() => onOpenTeam(child.groupId)}
              >
                <TeamMark name={child.name} />
                <span className="teams-row-text">
                  <span className="teams-row-name">{child.name}</span>
                </span>
                <DesktopIcon name="chevronRight" className="teams-chevron" />
              </button>
            ))}
          </div>
        </div>
      ) : null}

      <OwnsSection owned={owned} onOpenWork={onOpenWork} />

      {state.kind === "moving" ||
      (state.kind === "sending" && state.change.kind === "move") ? (
        <MoveIntoDialog
          tree={tree}
          teamId={teamId}
          pick={
            state.kind === "moving"
              ? state.pick
              : state.change.kind === "move"
                ? state.change.parentId
                : undefined
          }
          sending={sending}
          onPick={(parentId) => dispatch({ type: "pick", parentId })}
          onMove={commit}
          onCancel={() => dispatch({ type: "cancel" })}
        />
      ) : null}
      {state.kind === "adding" ||
      (state.kind === "sending" && state.change.kind === "add") ? (
        <AddPeopleDialog
          teamName={team.name}
          people={people}
          everyone={everyone}
          picks={
            state.kind === "adding"
              ? state.picks
              : state.change.kind === "add"
                ? state.change.membershipIds
                : []
          }
          sending={sending}
          onPick={(membershipIds) => dispatch({ type: "picks", membershipIds })}
          onAdd={commit}
          onCancel={() => dispatch({ type: "cancel" })}
          {...(addPeopleInvite?.status === "managed"
            ? {
                invite: {
                  status: "managed" as const,
                  onInvite: (email?: string) => {
                    dispatch({ type: "cancel" })
                    addPeopleInvite.onInvite(email)
                  },
                },
              }
            : addPeopleInvite
              ? { invite: addPeopleInvite }
              : {})}
        />
      ) : null}
      {state.kind === "deleting" ||
      (state.kind === "sending" && state.change.kind === "delete") ? (
        <DeleteTeamDialog
          tree={tree}
          teamId={teamId}
          owned={owned}
          blocked={state.kind === "deleting" ? state.blocked : undefined}
          sending={sending}
          onMoveWork={onMoveWork}
          onOpenTeam={(id) => {
            dispatch({ type: "cancel" })
            onOpenTeam(id)
          }}
          onDelete={commit}
          onCancel={() => dispatch({ type: "cancel" })}
        />
      ) : null}
    </div>
  )
}
