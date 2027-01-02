import { Button } from "@nessa-ui/react/button"
import { DiffCounts } from "@nessa-ui/react/diff-file"
import { useEffect, useRef, useState } from "react"
import { notRunning, troubleWords } from "../../../services/model/run-app"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../../ui/menu"
import { openView, setChangesMode } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import {
  hasWork,
  isAdded,
  isCombining,
  type WorkChange,
  type WorkRefusal,
  type WorkState,
} from "../../model/chat-work"
import type { StandingTurn } from "../../model/changed-turns"
import { useFreshStandingTurn } from "../chrome/changed-turns-source"
import { useChanges, type Changes } from "../chrome/changes-source"
import { useWork } from "../chrome/work-source"
import { RunApp } from "./run-app"
import {
  besideTheCount,
  filesWords,
  combiningWords,
  filesInTheWay,
  mergeWords,
  refusalWords,
  standing,
  unsolvedWords,
} from "./work-words"
import "./work-card.css"

const mostNamed = 100

export function WorkCard({ sessionId }: { sessionId: string }) {
  const { state, isWorking, change } = useWork(sessionId)
  const turn = useFreshStandingTurn(sessionId)
  const changes = useChanges(sessionId, { readOnOpen: false })
  const { work, told, latest, over, doing, refused } = state
  const counted = useRef(told)
  useEffect(() => {
    if (work && changes && counted.current !== told) changes.refresh()
    counted.current = told
  }, [work, told, changes])
  const [app, setApp] = useState(notRunning)
  const acts = useRef<HTMLDivElement>(null)
  const pressed = useRef<WorkChange | null>(null)
  const press = (asked: WorkChange) => {
    pressed.current = asked
    change(asked)
  }
  const combines = isCombining(state)
  useEffect(() => {
    if (pressed.current === null || doing !== null || over !== latest) return
    if (isWorking || combines) return
    const again = `button[data-chat-work-asks="${pressed.current}"]`
    pressed.current = null
    const focused = document.activeElement
    if (focused !== null && focused !== document.body) return
    const left =
      acts.current?.querySelector<HTMLElement>(again) ??
      acts.current?.querySelector<HTMLElement>("button[data-chat-work-asks]")
    left?.focus({ preventScroll: true })
  }, [doing, over, latest, isWorking, combines])
  const stands = work !== null && hasWork(state)
  if (isWorking || !(stands || turn)) return null
  const isBusy = doing !== null || combines
  return (
    <div
      className="work-card"
      role="group"
      aria-label="This chat’s work"
      data-chat-work={!stands ? undefined : isAdded(state) ? "added" : "not-added"}
      data-chat-work-doing={doing ?? undefined}
      data-chat-work-combining={combines ? "" : undefined}
    >
      <div className="work-card-row">
        {turn ? (
          <TurnStanding turn={turn} sessionId={sessionId} />
        ) : (
          <Standing state={state} changes={changes} sessionId={sessionId} />
        )}
        {stands ? (
          <div className="work-card-acts" ref={acts}>
            <RunApp key={sessionId} sessionId={sessionId} app={app} setApp={setApp} />
            {work.canUndo || doing === "undo" ? (
              <Merged
                isUndoing={doing === "undo"}
                isEarlier={work.canAdd}
                disabled={isBusy}
                onUndo={() => press("undo")}
              />
            ) : null}
            {work.canAdd || doing === "add" ? (
              <Button
                variant="inverse"
                size="30"
                disabled={isBusy}
                className="work-card-merge"
                data-chat-work-asks="add"
                title={`Merge into ${work.into}`}
                onClick={() => press("add")}
              >
                <span>{mergeWords(doing === "add", work)}</span>
              </Button>
            ) : null}
          </div>
        ) : null}
      </div>
      <div role="status">
        {app.wait || app.asks ? (
          <span className="sr-only">
            {app.wait ? "Starting the app" : "Asking the agent"}
          </span>
        ) : null}
        {app.trouble ? (
          <p className="work-card-app">{troubleWords(app.trouble)}</p>
        ) : null}
        {!stands ? null : refused ? (
          <Refused refusal={refused} into={work.into} />
        ) : combines ? (
          <p className="work-card-app">{combiningWords(work.into)}</p>
        ) : work.unsolved.length > 0 ? (
          <InTheWay
            why="unsolved"
            says={unsolvedWords}
            files={work.unsolved}
            more={work.unsolved.length >= mostNamed}
          />
        ) : isAdded(state) ? (
          <span className="sr-only">Merged into {work.into}</span>
        ) : null}
      </div>
    </div>
  )
}

function Standing({
  state,
  changes,
  sessionId,
}: {
  state: WorkState
  changes: Changes | null
  sessionId: string
}) {
  const dispatch = useWorkspaceDispatch()
  const listing = changes?.state.listing
  const ready = listing?.state === "ready" && listing.files.length > 0 ? listing : null
  const isCounting = changes?.state.listing === null && changes.state.failure === null
  const words = standing(state, isCounting ? null : (ready?.totals.files ?? 0))
  const label = (
    <>
      <span className="work-card-name" title={words}>
        {words}
      </span>
    </>
  )
  if (!ready) return <span className="work-card-standing">{label}</span>
  return (
    <button
      type="button"
      className="work-card-standing"
      data-chat-work-files=""
      onClick={() => {
        dispatch(openView({ kind: "changes", sessionId }))
        dispatch(setChangesMode({ mode: "diff" }))
      }}
    >
      {label}
      <DiffCounts
        className="work-card-counts"
        additions={ready.totals.additions}
        deletions={ready.totals.deletions}
      />
      <DesktopIcon name="chevronRight" size={14} aria-hidden="true" />
    </button>
  )
}

function TurnStanding({ turn, sessionId }: { turn: StandingTurn; sessionId: string }) {
  const dispatch = useWorkspaceDispatch()
  const { turnId, changed } = turn.turn
  const value = besideTheCount(turn)
  return (
    <button
      type="button"
      className="work-card-standing"
      data-chat-work-files=""
      data-turn-changed={turnId}
      title="See what this turn changed"
      onClick={() => dispatch(openView({ kind: "changes", sessionId, turnId }))}
    >
      <span className="work-card-name">
        {filesWords(changed.files)}
        <span className="work-card-changed"> changed</span>
      </span>
      <DiffCounts
        className="work-card-counts"
        additions={changed.additions}
        deletions={changed.deletions}
      />
      {value ? <span className="work-card-value">{value}</span> : null}
      <DesktopIcon name="chevronRight" size={14} aria-hidden="true" />
    </button>
  )
}

function Merged({
  isUndoing,
  isEarlier,
  disabled,
  onUndo,
}: {
  isUndoing: boolean
  isEarlier: boolean
  disabled: boolean
  onUndo: () => void
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button
          variant="plain"
          size="30"
          className="work-card-merged"
          disabled={disabled}
          data-chat-work-asks="undo"
        >
          <span>
            {isUndoing ? "Undoing…" : "Merged"}
            {isEarlier && !isUndoing ? (
              <span className="work-card-since"> earlier</span>
            ) : null}
          </span>
          <DesktopIcon name="chevronDown" size={14} aria-hidden="true" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <MenuItem onSelect={onUndo}>Undo merge</MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function Refused({ refusal, into }: { refusal: WorkRefusal; into: string }) {
  return <InTheWay {...refusal} says={refusalWords(refusal, into)} />
}

function InTheWay({
  why,
  says,
  files,
  more,
}: {
  why: WorkRefusal["why"] | "unsolved"
  says: string
  files: readonly string[]
  more: boolean
}) {
  const { shown, rest } = filesInTheWay({ files, more })
  return (
    <div className="work-card-refused" data-chat-work-refused={why}>
      <p>{says}</p>
      {shown.length > 0 ? (
        <ul>
          {shown.map((file) => (
            <li key={file}>{file}</li>
          ))}
          {rest ? <li>{rest}</li> : null}
        </ul>
      ) : null}
    </div>
  )
}
