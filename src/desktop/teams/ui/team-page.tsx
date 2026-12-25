import { useEffect, useReducer, useRef, type ReactNode } from "react"
import { groupRefusal, personRefusal } from "@nessa/client/internal"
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
import { personName } from "../../../conversation"
import { countOf, type OwnedWork, type TeamPerson } from "../model/owner"
import {
  initialTeamPage,
  teamPageReducer,
  type TeamChange,
  type TeamPageState,
} from "../model/team-page"
import type { Shown } from "../model/team-reads"
import { childrenOf, pathOf, type TeamTree } from "../model/team-tree"
import { AddPeopleDialog, type AddPeopleInvite } from "./add-people-dialog"
import { DeleteTeamDialog } from "./delete-team-dialog"
import { MoveIntoDialog } from "./move-into-dialog"
import { refusalText } from "./refusal-text"
import { PeopleSection, type PeopleList } from "./people-section"
import { TeamMark } from "./team-marks"
import "./teams.css"
import { composing } from "../../ui/composing"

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
  inviteAction?: ReactNode
  invites?: ReactNode
  costLimit?: ReactNode
  modelKeys?: ReactNode
  onPersonLimit?: (person: TeamPerson, anchor: HTMLElement) => void
  onAddingPeople?: () => void
  addPeopleInvite?: AddPeopleInvite
}

function PersonActions({
  person,
  disabled,
  removable,
  onRename,
  onRemove,
  onLimit,
  onClosed,
}: {
  person: TeamPerson
  disabled: boolean
  removable: boolean
  onRename: (revision: number, trigger: HTMLElement | null) => void
  onRemove: (membershipId: string) => void
  onLimit?: (anchor: HTMLElement) => void
  onClosed: () => void
}) {
  const renaming = useRef(false)
  const limiting = useRef(false)
  const trigger = useRef<HTMLButtonElement>(null)
  const { revision, membershipId } = person
  const canRemove = removable && membershipId !== undefined
  if (revision === undefined && !canRemove && !onLimit) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          ref={trigger}
          variant="plain"
          size="icon-sm"
          className="teams-person-actions"
          aria-label={`Actions for ${person.name}`}
          disabled={disabled}
        >
          <DesktopIcon name="moreHorizontal" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        onCloseAutoFocus={(event) => {
          if (limiting.current) {
            limiting.current = false
            event.preventDefault()
            return
          }
          if (!renaming.current) return
          renaming.current = false
          event.preventDefault()
          onClosed()
        }}
      >
        {revision === undefined ? null : (
          <MenuItem
            data-close-immediately
            onSelect={() => {
              renaming.current = true
              onRename(revision, trigger.current)
            }}
          >
            Rename
          </MenuItem>
        )}
        {onLimit ? (
          <MenuItem
            data-close-immediately
            onSelect={() => {
              limiting.current = true
              if (trigger.current) onLimit(trigger.current)
            }}
          >
            Set cost limit…
          </MenuItem>
        ) : null}
        {canRemove ? (
          <MenuItem data-close-immediately onSelect={() => onRemove(membershipId)}>
            Remove from team
          </MenuItem>
        ) : null}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function pendingName(people: Shown<PeopleList>, state: TeamPageState): Shown<PeopleList> {
  if (people.kind !== "read" || state.kind !== "sending" || state.change.kind !== "name")
    return people
  const { principalId, name } = state.change
  return {
    ...people,
    value: {
      ...people.value,
      people: people.value.people.map((person) =>
        person.principalId === principalId
          ? { ...person, name: personName({ displayName: name }), displayName: name }
          : person,
      ),
    },
  }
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
  inviteAction,
  invites,
  costLimit,
  modelKeys,
  onPersonLimit,
  onAddingPeople,
  addPeopleInvite,
}: TeamPageProps) {
  const team = tree.byId.get(teamId)
  const [state, dispatch] = useReducer(teamPageReducer, initialTeamPage, (initial) =>
    startRenaming && team
      ? teamPageReducer(initial, { type: "rename", name: team.name })
      : initial,
  )
  const renameRef = useRef<HTMLInputElement>(null)
  const nameRef = useRef<HTMLInputElement>(null)
  const sent = useRef(0)
  const stateRef = useRef(state)
  stateRef.current = state
  const menuRef = useRef<HTMLButtonElement>(null)
  const returnTo = useRef<HTMLElement | null>(null)

  const wasIdle = useRef(true)

  const renameOnOpen = useRef(startRenaming)
  useEffect(() => {
    if (!renameOnOpen.current) return
    renameRef.current?.focus()
    renameRef.current?.select()
  }, [])

  useEffect(() => {
    const idle = state.kind === "idle"
    const settledBack = idle && !wasIdle.current
    wasIdle.current = idle
    if (!settledBack) return
    const timer = setTimeout(() => {
      const back = returnTo.current
      returnTo.current = null
      const at = document.activeElement
      if (at !== null && at !== document.body) return
      if (back?.isConnected) back.focus()
      else menuRef.current?.focus()
    }, 0)
    return () => clearTimeout(timer)
  }, [state.kind])

  useEffect(() => {
    if (state.kind !== "sending" || sent.current === state.seq) return
    sent.current = state.seq
    const seq = state.seq
    onChange(state.change).then(
      () => dispatch({ type: "settled", seq }),
      (error: unknown) =>
        dispatch({
          type: "refused",
          seq,
          code: groupRefusal(error) ?? personRefusal(error),
        }),
    )
  }, [state, onChange])

  if (!team) return null
  const above = pathOf(tree, teamId).slice(0, -1)
  const inside = childrenOf(tree, teamId)
  const sending = state.kind === "sending"
  const commit = () =>
    dispatch({ type: "commit", currentName: team.name, currentParent: team.parentId })

  return (
    <div className="teams-page">
      <header className="teams-head">
        <nav className="teams-crumb" aria-label="Where this team sits">
          <button type="button" onClick={() => onOpenTeam(undefined)}>
            Teams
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
                aria-label="Team name"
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
              aria-label="Team actions"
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
              Move into another team…
            </MenuItem>
            <MenuSeparator />
            <MenuItem
              data-close-immediately
              onSelect={() => dispatch({ type: "delete" })}
            >
              Delete team…
            </MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </header>
      <p className="teams-refusal" role="status">
        {state.kind === "idle" && state.refusal ? refusalText(state.refusal) : null}
      </p>

      <PeopleSection
        title="People"
        people={pendingName(people, state)}
        empty="Nobody yet"
        action={
          team.parentId === null ? (
            (inviteAction ?? undefined)
          ) : (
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
          )
        }
        nameOf={(person) => {
          if (state.kind === "naming" && state.principalId === person.principalId)
            return (
              <input
                ref={nameRef}
                className="teams-rename"
                data-person
                aria-label="Person's name"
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
            )
          return undefined
        }}
        side={(person) => (
          <>
            {person.admin ? <span>Admin</span> : null}
            <PersonActions
              person={person}
              disabled={state.kind !== "idle"}
              removable={team.parentId !== null}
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

      {team.parentId === null ? invites : null}

      {costLimit}

      {modelKeys}

      {profiles}

      {inside.length > 0 ? (
        <div className="teams-section">
          <div className="teams-section-head">
            <h3>Teams inside</h3>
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
                    {work.issues > 0 ? (
                      <span>{countOf(work.issues, "issue")}</span>
                    ) : null}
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
            : addPeopleInvite?.status === "unmanaged"
              ? {
                  invite: addPeopleInvite.onJoinOrganization
                    ? {
                        ...addPeopleInvite,
                        onJoinOrganization: () => {
                          dispatch({ type: "cancel" })
                          addPeopleInvite.onJoinOrganization?.()
                        },
                      }
                    : addPeopleInvite,
                }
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
