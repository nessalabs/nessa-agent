/**
 * The Issues layout's content: the chosen project's issues as a board or a
 * list, an issue's page, its peek, and — once a thread is opened — the panes,
 * with a way back. The board falls back to the list where five columns do
 * not fit; nothing scrolls sideways.
 */
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import { shallowEqual, useDispatch } from "react-redux"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { PageHeader } from "@nessa-ui/react/page-header"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import {
  Drawer,
  DrawerBody,
  DrawerContent,
  DrawerHeader,
  DrawerTitle,
} from "@nessa-ui/react/drawer"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectInFront, selectView } from "../../workspace/adapters/store/selectors"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { titleFrom } from "../../workspace/model/transcript"
import { boardFits, refusalText, type IssueStatusId } from "../model/board"
import {
  issuesActions,
  selectProjectCopy,
  type IssuesCopy,
} from "../adapters/store/issues-slice"
import { IssueDetail, useOpenThread } from "./issue-detail"
import { IssuesBoard } from "./issues-board"
import { IssuesList } from "./issues-list"
import { useFollowProject, useIssues } from "./issues-context"
import "./issues.css"

type Shown = { kind: "issues" } | { kind: "page"; issueId: string } | { kind: "panes" }

function useCopy(project: string): IssuesCopy {
  return useWorkspaceSelector((state) =>
    selectProjectCopy(
      state as unknown as Parameters<typeof selectProjectCopy>[0],
      project,
    ),
  )
}

/** The content region of the Issues layout, handed the panes by the shell. */
export function IssuesContent({ panes }: { panes: ReactNode }) {
  const project = useWorkspaceSelector(selectView).channelId
  const [shown, setShown] = useState<Shown>({ kind: "issues" })
  // A different project starts on its issues.
  useEffect(() => setShown({ kind: "issues" }), [project])
  // A chat brought to the front from anywhere (a notice, the switcher, the
  // Agents overview) is shown: the workspace owns what is in front.
  const inFront = useWorkspaceSelector(selectInFront)
  const seenInFront = useRef(inFront)
  useEffect(() => {
    if (seenInFront.current === inFront) return
    seenInFront.current = inFront
    if (inFront) setShown({ kind: "panes" })
  }, [inFront])
  const openThread = useOpenThread(() => setShown({ kind: "panes" }))
  if (shown.kind === "panes" || !project) {
    return (
      <div className="issues-panes">
        {project ? (
          <div className="issues-back">
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setShown({ kind: "issues" })}
            >
              ‹ Issues
            </Button>
          </div>
        ) : null}
        {panes}
      </div>
    )
  }
  return (
    <IssuesView
      key={project}
      project={project}
      page={shown.kind === "page" ? shown.issueId : null}
      onOpenPage={(issueId) => setShown({ kind: "page", issueId })}
      onClosePage={() => setShown({ kind: "issues" })}
      onOpenThread={openThread}
    />
  )
}

/** The width of whichever view element is mounted now, followed as it changes. */
function useWidth() {
  const [width, setWidth] = useState<number | null>(null)
  const observer = useRef<ResizeObserver | null>(null)
  const ref = useCallback((element: HTMLDivElement | null) => {
    observer.current?.disconnect()
    observer.current = null
    if (!element) return
    const next = new ResizeObserver(([entry]) => {
      if (entry) setWidth(entry.contentRect.width)
    })
    next.observe(element)
    observer.current = next
  }, [])
  useEffect(() => () => observer.current?.disconnect(), [])
  return { ref, width }
}

/**
 * Where a project's issues come from, read from its source. Unknown until the
 * read answers: until then nothing is opened and nothing moves, since a
 * GitHub project opens its issues on GitHub and its mirrors move by its rules.
 * The read is asked again each time the copy turns Live.
 */
type IssueSource = "unknown" | "nessa" | "github"

function useSource(project: string, phase: IssuesCopy["phase"]): IssueSource {
  const issues = useIssues()
  const [source, setSource] = useState<IssueSource>("unknown")
  const live = phase === "live"
  useEffect(() => {
    if (!live) return
    let current = true
    issues
      .gateway(project)
      ?.readSource(parseQualifiedId(project).rawId)
      .then(
        (answer) =>
          current && setSource(answer.source.kind === "github" ? "github" : "nessa"),
        () => undefined,
      )
    return () => {
      current = false
    }
  }, [issues, project, live])
  return source
}

const phaseWords: Partial<Record<IssuesCopy["phase"], string>> = {
  loading: "Loading…",
  down: "Reconnecting…",
  replacing: "Catching up…",
}

export function IssuesView({
  project,
  page,
  onOpenPage,
  onClosePage,
  onOpenThread,
}: {
  project: string
  page: string | null
  onOpenPage: (issueId: string) => void
  onClosePage: () => void
  onOpenThread: (threadId: string) => void
}) {
  useFollowProject(project)
  const issues = useIssues()
  const dispatch = useDispatch()
  const copy = useCopy(project)
  const source = useSource(project, copy.phase)
  const tracked = source === "github"
  const channel = useWorkspaceSelector((state) =>
    state.workspace.channels.find((candidate) => candidate.id === project),
  )
  const [mode, setMode] = useState<"board" | "list">("board")
  const [peek, setPeek] = useState<string | null>(null)
  const [picking, setPicking] = useState<string | null>(null)
  const [creating, setCreating] = useState(false)
  const { ref, width } = useWidth()
  const fits = width === null || boardFits(width)
  const showing = mode === "board" && fits ? "board" : "list"
  const notice = useWorkspaceSelector(
    (state) =>
      (
        state as unknown as {
          issues: { notice?: { id: number; project: string; code?: string } }
        }
      ).issues.notice,
  )
  const ownNotice = notice?.project === project ? notice : undefined
  // A notice is said once: it stays until the person's next move.
  const said = (next: () => void) => () => {
    if (ownNotice) dispatch(issuesActions.noticeSeen({ id: ownNotice.id }))
    next()
  }

  if (!issues.available) {
    return (
      <div className="issues-view issues-view-empty">
        <EmptyState
          title="No issues here"
          description="This window is not connected to a gateway that keeps issues."
        />
      </div>
    )
  }

  if (copy.phase === "ended") {
    return (
      <div className="issues-view issues-view-empty">
        <EmptyState title="This board is closed" description={refusalText(copy.ended)} />
      </div>
    )
  }

  if (page) {
    return (
      <div className="issues-view" data-showing="page">
        <div className="issues-page-bar">
          <Button variant="ghost" size="sm" onClick={onClosePage}>
            ‹ {channel?.name ?? "Issues"}
          </Button>
        </div>
        <div className="issues-page">
          <IssueDetail
            key={page}
            project={project}
            issueId={page}
            variant="page"
            onOpenThread={onOpenThread}
          />
        </div>
      </div>
    )
  }

  const move = (next: { issueId: string; to: IssueStatusId }) => {
    if (ownNotice) dispatch(issuesActions.noticeSeen({ id: ownNotice.id }))
    if (next.to === "working") {
      setPicking(next.issueId)
      return
    }
    void issues.move(project, next, tracked)
  }

  return (
    <div className="issues-view" ref={ref} data-showing={showing} data-phase={copy.phase}>
      <PageHeader
        className="issues-header"
        title={channel?.name ?? "Issues"}
        actions={
          <div className="issues-header-actions">
            <SegmentedControl
              aria-label="Show issues as"
              value={showing}
              onValueChange={(value) => setMode(value as "board" | "list")}
            >
              <SegmentedControlOption value="board" disabled={!fits}>
                Board
              </SegmentedControlOption>
              <SegmentedControlOption value="list">List</SegmentedControlOption>
            </SegmentedControl>
            {source !== "nessa" ? null : (
              <Button size="sm" onClick={said(() => setCreating(true))}>
                New issue
              </Button>
            )}
          </div>
        }
      />
      <div className="issues-status" aria-live="polite">
        {phaseWords[copy.phase] ? (
          <span className="issues-phase">{phaseWords[copy.phase]}</span>
        ) : null}
        {!fits && mode === "board" ? (
          <span>The board needs a wider window. Showing the list.</span>
        ) : null}
        {ownNotice ? (
          <span className="issues-notice" data-notice={ownNotice.code ?? "lost"}>
            {refusalText(ownNotice.code)}
          </span>
        ) : null}
      </div>
      <div className="issues-body">
        {Object.keys(copy.held).length === 0 && copy.phase === "live" ? (
          <EmptyState
            title="No issues yet"
            description={
              tracked
                ? "Open issues on GitHub show up here."
                : "Say what should be true when it is done, and hand it to a thread."
            }
          />
        ) : showing === "board" ? (
          <IssuesBoard
            project={project}
            copy={copy}
            tracked={tracked}
            known={source !== "unknown"}
            onMove={move}
            onOpen={setPeek}
          />
        ) : (
          <IssuesList
            project={project}
            copy={copy}
            onOpen={onOpenPage}
            onPeek={setPeek}
          />
        )}
      </div>
      <Drawer
        open={peek !== null}
        modal={false}
        onOpenChange={(open) => {
          if (!open) setPeek(null)
        }}
      >
        <DrawerContent
          className="issues-peek"
          defaultSize="420px"
          aria-describedby={undefined}
        >
          <DrawerHeader className="issues-peek-head">
            <DrawerTitle>Issue</DrawerTitle>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                const id = peek
                setPeek(null)
                if (id) onOpenPage(id)
              }}
            >
              Open page
            </Button>
          </DrawerHeader>
          <DrawerBody>
            {peek ? (
              <IssueDetail
                key={peek}
                project={project}
                issueId={peek}
                variant="peek"
                onOpenThread={onOpenThread}
              />
            ) : null}
          </DrawerBody>
        </DrawerContent>
      </Drawer>
      {picking ? (
        <ThreadPicker
          project={project}
          onClose={() => setPicking(null)}
          onPick={(threadId) => {
            const issueId = picking
            setPicking(null)
            void issues.move(project, { issueId, to: "working", threadId }, tracked)
          }}
        />
      ) : null}
      {creating ? (
        <NewIssue project={project} onClose={() => setCreating(false)} />
      ) : null}
    </div>
  )
}

/** Which of the project's threads leads the work, asked when a card is dropped on Working. */
function ThreadPicker({
  project,
  onClose,
  onPick,
}: {
  project: string
  onClose: () => void
  onPick: (threadId: string) => void
}) {
  const sessions = useWorkspaceSelector(
    (state) =>
      Object.values(state.workspace.sessions)
        .filter((session) => session.channelId === project)
        .sort((a, b) => b.updatedAt - a.updatedAt)
        .slice(0, 50),
    shallowEqual,
  )
  return (
    <Dialog
      open
      size="sm"
      title="Hand it to which thread?"
      description="The thread leads the work and posts its updates here."
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
    >
      {sessions.length === 0 ? (
        <p className="issue-detail-quiet">
          This project has no threads yet. Start one first.
        </p>
      ) : (
        <ul className="issues-thread-choices">
          {sessions.map((session) => (
            <li key={session.id}>
              <button
                type="button"
                className="issue-thread"
                onClick={() => onPick(parseQualifiedId(session.id).rawId)}
              >
                <span className="issue-lead-name">{session.title || "Untitled"}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  )
}

/** An issue's title: the first sentence of what it asks, at most 110 characters. */
const issueTitleLength = 110

function NewIssue({ project, onClose }: { project: string; onClose: () => void }) {
  const issues = useIssues()
  const [prompt, setPrompt] = useState("")
  const [problem, setProblem] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const create = async () => {
    const gateway = issues.gateway(project)
    if (!gateway || prompt.trim().length === 0 || sending) return
    setSending(true)
    try {
      await gateway.create({
        projectId: parseQualifiedId(project).rawId,
        title: titleFrom(prompt, issueTitleLength),
        description: prompt.trim(),
      })
      onClose()
    } catch {
      setProblem("It was not opened. Nothing was sent again.")
      setSending(false)
    }
  }
  return (
    <Dialog
      open
      size="sm"
      title="New issue"
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
    >
      <form
        className="issues-new"
        onSubmit={(event) => {
          event.preventDefault()
          void create()
        }}
      >
        <textarea
          aria-label="What should be true when this is done?"
          placeholder="What should be true when this is done?"
          autoFocus
          value={prompt}
          onChange={(event) => setPrompt(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
              event.preventDefault()
              void create()
            }
          }}
        />
        <div className="issue-comment-actions">
          {problem ? <span className="issue-comment-problem">{problem}</span> : null}
          <Button
            type="submit"
            size="sm"
            disabled={sending || prompt.trim().length === 0}
          >
            Open issue
          </Button>
        </div>
      </form>
    </Dialog>
  )
}
