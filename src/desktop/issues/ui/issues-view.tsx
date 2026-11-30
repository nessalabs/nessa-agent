import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react"
import { useDispatch } from "react-redux"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { Kbd } from "@nessa-ui/react/kbd"
import { SearchField } from "@nessa-ui/react/search-field"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import type { IssueCard } from "@nessa/client"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectView } from "../../workspace/adapters/store/selectors"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { boardFits, refusalText, syncText, type IssueStatusId } from "../model/board"
import { shownStatus } from "../model/issue-copy"
import {
  inTab,
  issueTabs,
  listOrder,
  listRows,
  matches,
  tabCounts,
  type IssueTab,
} from "../model/issue-list"
import { issueText, issueTitle, tooLongText } from "../model/issue-text"
import {
  issuesActions,
  selectIssuesShown,
  selectProjectCopy,
  selectProjectNotice,
  selectSourceSync,
  selectSourceKind,
  type IssuesCopy,
  type IssuesState,
} from "../adapters/store/issues-store"
import { useWaiting } from "./issue-card"
import { StatusRing } from "./issue-glyphs"
import { IssueDetail, useOpenThread } from "./issue-detail"
import { IssuesBoard } from "./issues-board"
import { IssuesList } from "./issues-list"
import { useFollowProject, useIssues } from "./issues-context"
import { ThreadPicker, useProjectThreads } from "./thread-picker"
import "./issues.css"
import { ThreadAvatar } from "./thread-avatar"
import { AllIssuesView } from "./issues-all"

type WithIssues = { issues: IssuesState }

function useIssuesSelector<T>(select: (state: WithIssues) => T): T {
  return useWorkspaceSelector((state) => select(state as unknown as WithIssues))
}

export function useCanCreate(project: string | null): boolean {
  return useIssuesSelector(
    (state) => project !== null && selectSourceKind(state, project) === "nessa",
  )
}

function useCopy(project: string): IssuesCopy {
  return useIssuesSelector((state) => selectProjectCopy(state, project))
}

export function IssuesContent({ panes }: { panes: ReactNode }) {
  const project = useWorkspaceSelector(selectView).channelId
  const shown = useIssuesSelector(selectIssuesShown)
  const dispatch = useDispatch()
  const setShown = useCallback(
    (next: Parameters<typeof issuesActions.shown>[0]) =>
      dispatch(issuesActions.shown(next)),
    [dispatch],
  )
  useEffect(() => {
    setShown({ kind: "issues", scope: "project" })
  }, [setShown])
  const openThread = useOpenThread(() => setShown({ kind: "panes" }))
  if (shown.kind === "issues" && shown.scope === "all") {
    return (
      <AllIssuesView
        onOpenPage={(at, issueId) =>
          setShown({ kind: "page", project: at, issueId, from: "all" })
        }
        onOpenThread={openThread}
      />
    )
  }
  if (shown.kind === "page" && shown.from === "all") {
    const back = () => setShown({ kind: "issues", scope: "all" })
    return (
      <IssuesView
        key={shown.project}
        project={shown.project}
        page={shown.issueId}
        onOpenPage={(issueId) =>
          setShown({ kind: "page", project: shown.project, issueId, from: "all" })
        }
        onClosePage={back}
        onOpenThread={openThread}
      />
    )
  }
  if (shown.kind === "panes" || shown.kind === "agents" || !project) {
    return (
      <div className="issues-panes">
        {project ? (
          <div className="issues-back">
            <Button
              variant="plain"
              size="28"
              onClick={() => setShown({ kind: "issues", scope: "project" })}
            >
              <DesktopIcon name="chevronLeft" />
              Issues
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
      page={shown.kind === "page" && shown.project === project ? shown.issueId : null}
      onOpenPage={(issueId) => setShown({ kind: "page", project, issueId })}
      onClosePage={() => setShown({ kind: "issues", scope: "project" })}
      onOpenThread={openThread}
    />
  )
}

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

const phaseWords: Partial<Record<IssuesCopy["phase"], string>> = {
  loading: "Loading…",
  down: "Reconnecting…",
  replacing: "Catching up…",
}

function typedOutsideAField(event: KeyboardEvent): boolean {
  if (event.metaKey || event.ctrlKey || event.altKey) return false
  const target = event.target as HTMLElement
  return !target.closest("input, textarea, select, [contenteditable='true']")
}

function pressedOnAControl(event: KeyboardEvent): boolean {
  const target = event.target as HTMLElement
  return target.closest("button, a[href], [role='button'], [role='tab']") !== null
}

function holdFocus(node: HTMLDivElement | null) {
  if (node && !node.contains(document.activeElement)) node.focus({ preventScroll: true })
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
  const lastPage = useRef<string | null>(null)
  if (page) lastPage.current = page
  const issues = useIssues()
  const dispatch = useDispatch()
  const copy = useCopy(project)
  const source = useIssuesSelector((state) => selectSourceKind(state, project))
  const tracked = source === "github"
  const known = source === "nessa" || source === "github"
  const channel = useWorkspaceSelector((state) =>
    state.workspace.channels.find((candidate) => candidate.id === project),
  )
  const [mode, setMode] = useState<"list" | "board">("list")
  const [tab, setTab] = useState<IssueTab>("active")
  const [query, setQuery] = useState("")
  const [peek, setPeek] = useState<string | null>(null)
  const [picking, setPicking] = useState<string | null>(null)
  const [creating, setCreating] = useState(false)
  const search = useRef<HTMLInputElement>(null)
  const { ref, width } = useWidth()
  const fits = width === null || boardFits(width)
  const showing = mode === "board" && fits ? "board" : "list"
  const ownNotice = useIssuesSelector((state) => selectProjectNotice(state, project))
  const sync = useIssuesSelector((state) => selectSourceSync(state, project))
  const syncing = tracked && sync && copy.phase === "live" ? syncText(sync) : undefined
  const waiting = useWaiting(project)
  const status = useCallback(
    (card: IssueCard) => shownStatus(copy, card) as IssueStatusId,
    [copy],
  )
  const rows = useMemo(
    () => listRows(Object.values(copy.held), { tab, query, status, waiting }),
    [copy, tab, query, status, waiting],
  )
  const counts = useMemo(
    () => tabCounts(Object.values(copy.held).map((card) => shownStatus(copy, card))),
    [copy],
  )
  const order = useMemo(() => listOrder(rows), [rows])
  const unavailable = copy.phase === "down" && copy.downBecause === "issues_unavailable"
  const waitingWords = unavailable
    ? "Issues are unavailable on this gateway. Trying again…"
    : phaseWords[copy.phase]
  const canCreate = useCanCreate(project)
  const said = (next: () => void) => () => {
    if (ownNotice) dispatch(issuesActions.noticeSeen({ project, id: ownNotice.id }))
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
      <div
        className="issues-view issues-view-empty"
        data-phase="ended"
        data-ended={copy.ended}
      >
        <EmptyState title="This board is closed" description={refusalText(copy.ended)} />
      </div>
    )
  }

  if (page) {
    const at = order.indexOf(page)
    const card = Object.hasOwn(copy.held, page) ? copy.held[page] : undefined
    const step = (by: number) => {
      const next = order[at + by]
      if (at >= 0 && next) onOpenPage(next)
    }
    return (
      <div
        className="issues-view"
        data-showing="page"
        ref={holdFocus}
        tabIndex={-1}
        onKeyDown={(event) => {
          if (!typedOutsideAField(event)) return
          if (event.key === "j") step(1)
          else if (event.key === "k") step(-1)
          else if (event.key === "Escape") onClosePage()
          else return
          event.preventDefault()
        }}
      >
        <div className="issues-bar issues-page-bar">
          <Button
            variant="plain"
            size="icon-sm"
            aria-label="Back to the issues"
            className="issues-back-button"
            onClick={onClosePage}
          >
            <DesktopIcon name="chevronLeft" />
          </Button>
          <nav className="issues-crumb" aria-label="Where you are">
            <button type="button" onClick={onClosePage}>
              {channel?.name ?? "Issues"}
            </button>
            <span aria-hidden="true">/</span>
            <span className="issues-crumb-current">#{card?.number ?? ""}</span>
          </nav>
          <span className="issues-spacer" />
          {at >= 0 ? (
            <span className="issues-position">
              {at + 1} / {order.length}
            </span>
          ) : null}
          <Button
            variant="plain"
            size="icon-sm"
            aria-label="Previous issue"
            disabled={at <= 0}
            onClick={() => step(-1)}
          >
            <DesktopIcon name="chevronUp" />
          </Button>
          <Button
            variant="plain"
            size="icon-sm"
            aria-label="Next issue"
            disabled={at < 0 || at >= order.length - 1}
            onClick={() => step(1)}
          >
            <DesktopIcon name="chevronDown" />
          </Button>
        </div>
        {ownNotice ? (
          <div className="issues-status" aria-live="polite">
            <span className="issues-notice" data-notice={ownNotice.code ?? "lost"}>
              {ownNotice.text ?? refusalText(ownNotice.code)}
            </span>
          </div>
        ) : null}
        <div className="issues-page">
          <IssueDetail
            key={page}
            project={project}
            issueId={page}
            variant="page"
            onOpenThread={onOpenThread}
            onOpenIssue={onOpenPage}
          />
        </div>
      </div>
    )
  }

  const move = (next: { issueId: string; to: IssueStatusId }) => {
    if (ownNotice) dispatch(issuesActions.noticeSeen({ project, id: ownNotice.id }))
    if (next.to === "working") {
      setPicking(next.issueId)
      return
    }
    void issues.move(project, next)
  }
  const boardCopy = {
    ...copy,
    held: Object.fromEntries(
      Object.entries(copy.held).filter(
        ([, card]) => inTab(tab, status(card)) && matches(card, query),
      ),
    ),
  }

  return (
    <div
      className="issues-view"
      ref={ref}
      data-project={project}
      data-showing={showing}
      data-phase={copy.phase}
      onKeyDown={(event) => {
        if (!typedOutsideAField(event)) return
        if (event.key === "c" && canCreate) said(() => setCreating(true))()
        else if (event.key === "/") search.current?.focus()
        else return
        event.preventDefault()
      }}
    >
      <header className="issues-bar issues-header">
        <h1 className="issues-title">{channel?.name ?? "Issues"}</h1>
        <span className="issues-spacer" />
        {canCreate ? (
          <Button
            variant="inverse"
            size="30"
            press="scale"
            className="issues-new-button"
            onClick={said(() => setCreating(true))}
          >
            <DesktopIcon name="add" />
            New issue
          </Button>
        ) : null}
      </header>
      <div className="issues-tabs-row">
        <Tabs value={tab} onValueChange={(value) => setTab(value as IssueTab)}>
          <TabsList aria-label="Which issues" className="issues-tabs">
            {issueTabs.map((each) => (
              <TabsTrigger key={each.id} value={each.id} className="issues-tab">
                {each.label}
                <span className="issues-count">{counts[each.id]}</span>
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
        <span className="issues-spacer" />
        <SegmentedControl
          aria-label="Show issues as"
          className="issues-mode"
          value={showing}
          onValueChange={(value) => setMode(value as "board" | "list")}
        >
          <SegmentedControlOption value="list">List</SegmentedControlOption>
          <SegmentedControlOption value="board" disabled={!fits}>
            Board
          </SegmentedControlOption>
        </SegmentedControl>
        <SearchField
          ref={search}
          className="issues-search"
          aria-label="Search issues"
          placeholder="Search"
          value={query}
          onValueChange={setQuery}
          shortcut="/"
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              setQuery("")
              event.currentTarget.blur()
            }
          }}
        />
      </div>
      <div className="issues-status" aria-live="polite">
        {waitingWords ? <span className="issues-phase">{waitingWords}</span> : null}
        {!fits && mode === "board" ? (
          <span>The board needs a wider window. Showing the list.</span>
        ) : null}
        {syncing ? (
          <span className="issues-sync" data-sync={sync?.lastOutcome}>
            {syncing}
          </span>
        ) : null}
        {ownNotice ? (
          <span className="issues-notice" data-notice={ownNotice.code ?? "lost"}>
            {ownNotice.text ?? refusalText(ownNotice.code)}
          </span>
        ) : null}
      </div>
      <div className="issues-body">
        {Object.keys(copy.held).length === 0 && unavailable ? (
          <EmptyState
            title="Issues are unavailable"
            description="This gateway could not open its issue store. Nessa keeps trying."
          />
        ) : Object.keys(copy.held).length === 0 &&
          copy.phase !== "live" ? null : Object.keys(copy.held).length === 0 ? (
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
            tab={tab}
            copy={boardCopy}
            tracked={tracked}
            known={known}
            onMove={move}
            onOpen={setPeek}
          />
        ) : rows.length === 0 ? (
          <EmptyState
            title={query.trim() ? "Nothing matches" : "Nothing here"}
            description={
              query.trim() ? "Try fewer words." : "Issues in this tab show up here."
            }
          />
        ) : (
          <IssuesList
            projectOf={() => project}
            rows={rows}
            pending={(issueId) => Object.hasOwn(copy.pending, issueId)}
            onOpen={onOpenPage}
            onPeek={setPeek}
            startAt={lastPage.current}
          />
        )}
      </div>
      <footer className="issues-keys" aria-hidden="true">
        <Kbd>J</Kbd>
        <Kbd>K</Kbd>
        <span>move</span>
        <Kbd>↵</Kbd>
        <span>open</span>
        <Kbd>Space</Kbd>
        <span>peek</span>
        {canCreate ? (
          <>
            <Kbd>C</Kbd>
            <span>new</span>
          </>
        ) : null}
      </footer>
      {peek ? (
        <Dialog
          open
          size="full"
          title="Issue"
          className="issues-peek"
          overlayClassName="issues-peek-overlay"
          showCloseButton={false}
          onOpenChange={(open) => {
            if (!open) setPeek(null)
          }}
        >
          <div className="issues-peek-bar">
            {Object.hasOwn(copy.held, peek) ? (
              <>
                <StatusRing status={shownStatus(copy, copy.held[peek] as IssueCard)} />
                <span className="issues-peek-number">#{copy.held[peek]?.number}</span>
              </>
            ) : null}
            <span className="issues-spacer" />
            <Button
              variant="plain"
              size="28"
              onClick={() => {
                const id = peek
                setPeek(null)
                onOpenPage(id)
              }}
            >
              Open page
            </Button>
            <Button
              variant="plain"
              size="icon-sm"
              aria-label="Close"
              onClick={() => setPeek(null)}
            >
              <DesktopIcon name="close" />
            </Button>
          </div>
          <div
            className="issues-peek-body"
            onKeyDown={(event) => {
              if (
                event.key === " " &&
                typedOutsideAField(event) &&
                !pressedOnAControl(event)
              ) {
                event.preventDefault()
                setPeek(null)
              }
            }}
          >
            <IssueDetail
              key={peek}
              project={project}
              issueId={peek}
              variant="peek"
              onOpenThread={onOpenThread}
              onOpenIssue={setPeek}
            />
          </div>
        </Dialog>
      ) : null}
      {picking ? (
        <ThreadPicker
          project={project}
          onClose={() => setPicking(null)}
          onPick={(threadId) => {
            const issueId = picking
            setPicking(null)
            void issues.move(project, { issueId, to: "working", threadId })
          }}
        />
      ) : null}
      {creating ? (
        <NewIssue project={project} onClose={() => setCreating(false)} />
      ) : null}
    </div>
  )
}

export function NewIssue({ project, onClose }: { project: string; onClose: () => void }) {
  const issues = useIssues()
  const channels = useWorkspaceSelector((state) => state.workspace.channels)
  const [target, setTarget] = useState(project)
  const threads = useProjectThreads(target)
  const [lead, setLead] = useState("")
  const [prompt, setPrompt] = useState("")
  const [problem, setProblem] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const field = useRef<HTMLTextAreaElement>(null)
  const gatewayId = parseQualifiedId(project).gatewayId
  const projects = channels.filter(
    (channel) => parseQualifiedId(channel.id).gatewayId === gatewayId,
  )
  const chosen = threads.find((thread) => thread.id === lead)
  const create = async () => {
    const gateway = issues.gateway(target)
    if (!gateway || sending) return
    const asked = issueText(prompt, gateway.bounds)
    if (asked.kind === "empty") return
    if (asked.kind === "too-long") {
      setProblem(tooLongText(asked))
      return
    }
    setSending(true)
    setProblem(null)
    try {
      await gateway.create({
        project: target,
        title: issueTitle(asked.text, gateway.bounds),
        description: asked.text,
        ...(chosen ? { leadThreadId: parseQualifiedId(chosen.id).rawId } : {}),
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
      size="lg"
      title="New issue"
      className="issues-new"
      overlayClassName="issues-new-overlay"
      showCloseButton={false}
      initialFocus={field}
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
    >
      <form
        className="issues-new-form"
        onSubmit={(event) => {
          event.preventDefault()
          void create()
        }}
      >
        <textarea
          ref={field}
          aria-label="What should be true when this is done?"
          placeholder="What should be true when this is done?"
          value={prompt}
          onChange={(event) => setPrompt(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
              event.preventDefault()
              void create()
            }
          }}
        />
        {problem ? <p className="issues-new-problem">{problem}</p> : null}
        <div className="issues-new-foot">
          <label className="issues-chip">
            <DesktopIcon name="folder" />
            <select
              aria-label="Project"
              value={target}
              onChange={(event) => {
                setTarget(event.target.value)
                setLead("")
              }}
            >
              {projects.map((channel) => (
                <option key={channel.id} value={channel.id}>
                  {channel.name}
                </option>
              ))}
            </select>
            <DesktopIcon name="chevronDown" className="issues-chip-caret" />
          </label>
          <label className="issues-chip">
            {chosen ? <ThreadAvatar sessionId={chosen.id} name={chosen.title} /> : null}
            <select
              aria-label="Hand to"
              value={lead}
              onChange={(event) => setLead(event.target.value)}
            >
              <option value="">Nobody yet</option>
              {threads.map((thread) => (
                <option key={thread.id} value={thread.id}>
                  {thread.title || "Untitled"}
                </option>
              ))}
            </select>
            <DesktopIcon name="chevronDown" className="issues-chip-caret" />
          </label>
          <span className="issues-spacer" />
          <Kbd className="issue-kbd">⌘↵</Kbd>
          <Button type="button" variant="plain" size="30" onClick={onClose}>
            Cancel
          </Button>
          <Button
            type="submit"
            variant="inverse"
            size="30"
            press="scale"
            disabled={sending || prompt.trim().length === 0}
          >
            Create issue
          </Button>
        </div>
      </form>
    </Dialog>
  )
}
