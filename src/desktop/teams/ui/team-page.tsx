import { useEffect, useReducer, useRef, useState } from "react"
import { groupRefusal } from "@nessa/client"
import { Button } from "@nessa-ui/react/button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import { DesktopIcon } from "../../ui/icons"
import { countOf, peopleCount, type OwnedWork, type TeamPerson } from "../model/owner"
import { initialTeamPage, teamPageReducer, type TeamChange } from "../model/team-page"
import {
  childrenOf,
  pathOf,
  peopleShown,
  shownOf,
  insideOf,
  type TeamTree,
} from "../model/team-tree"
import { DeleteTeamDialog } from "./delete-team-dialog"
import { MoveIntoDialog } from "./move-into-dialog"
import { refusalText } from "./refusal-text"
import { PersonMark, TeamMark } from "./team-marks"
import "./teams.css"

type TeamPageProps = {
  tree: TeamTree
  teamId: string
  people: readonly TeamPerson[]
  owned: readonly OwnedWork[]
  onOpenTeam: (teamId: string | undefined) => void
  onOpenWork?: (workId: string) => void
  onMoveWork?: (workId: string) => void
  onAddPeople?: () => void
  onRemovePerson?: (person: TeamPerson) => void
  onChange: (change: TeamChange) => Promise<void>
  startRenaming?: boolean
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
  onAddPeople,
  onRemovePerson,
  onChange,
  startRenaming,
}: TeamPageProps) {
  const team = tree.byId.get(teamId)
  const [state, dispatch] = useReducer(teamPageReducer, initialTeamPage, (initial) =>
    startRenaming && team
      ? teamPageReducer(initial, { type: "rename", name: team.name })
      : initial,
  )
  const [allPeople, setAllPeople] = useState(false)
  const renameRef = useRef<HTMLInputElement>(null)
  const sent = useRef(0)
  const stateRef = useRef(state)
  stateRef.current = state
  const menuRef = useRef<HTMLButtonElement>(null)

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
      const at = document.activeElement
      if (at === null || at === document.body) menuRef.current?.focus()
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
          code: groupRefusal(error),
        }),
    )
  }, [state, onChange])

  if (!team) return null
  const above = pathOf(tree, teamId).slice(0, -1)
  const inside = childrenOf(tree, teamId)
  const { shown, hidden } = shownOf(people, allPeople)
  const sending = state.kind === "sending"
  const commit = () =>
    dispatch({ type: "commit", currentName: team.name, currentParent: team.parentId })

  return (
    <div className="teams-page">
      <nav className="teams-crumb" aria-label="Where this team sits">
        <button type="button" onClick={() => onOpenTeam(undefined)}>
          Teams
        </button>
        {above.slice(1).map((each) => (
          <span key={each.id} className="teams-crumb-step">
            <DesktopIcon name="chevronRight" />
            <button type="button" onClick={() => onOpenTeam(each.id)}>
              {each.name}
            </button>
          </span>
        ))}
      </nav>
      <header className="teams-head">
        {state.kind === "renaming" ? (
          <input
            ref={renameRef}
            className="teams-rename"
            aria-label="Team name"
            value={state.draft}
            onChange={(event) => dispatch({ type: "edit", draft: event.target.value })}
            onBlur={() => {
              if (document.hasFocus()) commit()
            }}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return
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

      <div className="teams-section">
        <div className="teams-section-head">
          <h3>People</h3>
          {onAddPeople ? (
            <button type="button" className="teams-text-button" onClick={onAddPeople}>
              Add people…
            </button>
          ) : null}
        </div>
        <div className="teams-card">
          {shown.length === 0 ? <p className="teams-empty">Nobody yet</p> : null}
          {shown.map((person) => (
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
                {onRemovePerson && person.removable !== false ? (
                  <button
                    type="button"
                    className="teams-text-button"
                    data-quiet
                    onClick={() => onRemovePerson(person)}
                  >
                    Remove
                  </button>
                ) : null}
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

      {inside.length > 0 ? (
        <div className="teams-section">
          <div className="teams-section-head">
            <h3>Teams inside</h3>
          </div>
          <div className="teams-card">
            {inside.map((child) => (
              <button
                key={child.id}
                type="button"
                className="teams-item"
                onClick={() => onOpenTeam(child.id)}
              >
                <TeamMark name={child.name} />
                <span className="teams-row-text">
                  <span className="teams-row-name">{child.name}</span>
                  {insideOf(tree, child.id) > 0 ? (
                    <span className="teams-row-detail">
                      {countOf(insideOf(tree, child.id), "team")} inside
                    </span>
                  ) : null}
                </span>
                <span className="teams-row-side">{peopleCount(child.memberCount)}</span>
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
