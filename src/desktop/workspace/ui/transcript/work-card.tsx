import { Button } from "@nessa-ui/react/button"
import { DiffCounts } from "@nessa-ui/react/diff-file"
import { useEffect, useRef, useState } from "react"
import { notRunning, troubleWords } from "../../../services/model/run-app"
import { DesktopIcon } from "../../../ui/icons"
import { openView, setChangesMode } from "../../adapters/store/commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import {
  hasWork,
  isAdded,
  isCombining,
  type ChatWork,
  type WorkChange,
  type WorkRefusal,
  type WorkState,
} from "../../model/chat-work"
import { useChanges, type Changes } from "../chrome/changes-source"
import { useWork } from "../chrome/work-source"
import { RunApp } from "./run-app"
import {
  combiningWords,
  filesInTheWay,
  refusalWords,
  standing,
  unsolvedWords,
} from "./work-words"
import "./work-card.css"

const mostNamed = 100

export function WorkCard({ sessionId }: { sessionId: string }) {
  const { state, isWorking, change } = useWork(sessionId)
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
  if (isWorking || work === null || !hasWork(state)) return null
  const isBusy = doing !== null || combines
  return (
    <div
      className="work-card"
      role="group"
      aria-label="This chat’s work"
      data-chat-work={isAdded(state) ? "added" : "not-added"}
      data-chat-work-doing={doing ?? undefined}
      data-chat-work-combining={combines ? "" : undefined}
    >
      <div className="work-card-row">
        <Standing state={state} changes={changes} sessionId={sessionId} />
        <div className="work-card-acts" ref={acts}>
          <RunApp key={sessionId} sessionId={sessionId} app={app} setApp={setApp} />
          {work.canUndo || doing === "undo" ? (
            <Button
              variant="tinted"
              size="30"
              disabled={isBusy}
              data-chat-work-asks="undo"
              onClick={() => press("undo")}
            >
              {doing === "undo" ? "Undoing…" : "Undo"}
            </Button>
          ) : null}
          {work.canAdd || doing === "add" ? (
            <Button
              variant="inverse"
              size="30"
              disabled={isBusy}
              data-chat-work-asks="add"
              onClick={() => press("add")}
            >
              {addWords(doing === "add", work)}
            </Button>
          ) : null}
        </div>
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
        {refused ? (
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
          <span className="sr-only">Added to {work.into}</span>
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
      {isAdded(state) ? <DesktopIcon name="check" size={16} aria-hidden="true" /> : null}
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

function addWords(isAdding: boolean, work: ChatWork): string {
  if (isAdding) return "Adding…"
  if (work.combining) return "Combining…"
  return work.unsolved.length > 0 ? "Combine again" : "Add to project"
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
