import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react"
import { boardGateway } from "../model/board-key"
import { useDispatch } from "react-redux"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { KeepToSteps } from "../../steady/steady"
import { adopt, openInMock } from "../../steady/run"
import { EmptyArt } from "@nessa-ui/react/empty-art"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { SearchField } from "@nessa-ui/react/search-field"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import { issueRefusal, type IssueCard } from "@nessa/client/internal"
import { AgentMark } from "../../../onboarding/ui/agent-mark"
import { agentName } from "../../workspace/model/workspace-index"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { boardFits, refusalText, syncText, type IssueStatusId } from "../model/board"
import { boardCards, providerOnly, shownStatus } from "../model/issue-copy"
import {
  issueTabs,
  listOrder,
  listRows,
  matches,
  tabCounts,
  type IssueTab,
} from "../model/issue-list"
import { issueText, issueTitle, tooLongText } from "../model/issue-text"
import {
  channelOf,
  channelStartsOn,
  modelsWhere,
  isDefaultChannel,
} from "../../workspace/application/workspace-state"
import { choiceOrDefault, leadChoices, nobody } from "./lead-choice"
import {
  issuesActions,
  selectCreating,
  selectIssuesShown,
  selectProjectCopy,
  selectProjectSource,
  selectProjectNotice,
  selectSourceSync,
  selectSourceKind,
  type IssuesCopy,
  type IssuesState,
} from "../adapters/store/issues-store"
import { useWaiting } from "./issue-card"
import { IssueDetail, useOpenThread } from "./issue-detail"
import { IssuePage } from "./issue-page"
import { ProviderDetail, useProviderCards } from "./provider-cards"
import { IssuesBoard } from "./issues-board"
import { IssuesList } from "./issues-list"
import { useFollowProject, useIssues } from "./issues-context"
import { ThreadPicker } from "./thread-picker"
import {
  IssuePeek,
  NoRows,
  tasksUnavailable,
  typedOutsideAField,
  waitingWords,
} from "./issues-parts"
import { ProjectsPage } from "./projects-page"
import "./issues.css"
import { useWidth } from "./use-width"
import { AllIssuesView } from "./issues-all"
import { AppHomes } from "./app-homes"
import { KeptPages } from "./kept-pages"
import { ProjectPage } from "./project-page"
import { offers, type Viewer } from "../../workspace/model/viewer"
import type { OpenIssue } from "./open-issue"

type WithIssues = { issues: IssuesState }

function useIssuesSelector<T>(select: (state: WithIssues) => T): T {
  return useWorkspaceSelector((state) => select(state as unknown as WithIssues))
}

export type { OpenIssue }

export function useNewTask(project: string | null): boolean {
  const dispatch = useDispatch()
  const creating = useIssuesSelector(selectCreating)
  const source = useIssuesSelector((state) =>
    project === null ? null : selectSourceKind(state, project),
  )
  const refused = creating && source !== undefined && source !== "nessa"
  useEffect(() => {
    if (refused) dispatch(issuesActions.newTaskClosed())
  }, [refused, dispatch])
  return creating && source === "nessa"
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
  const shown = useIssuesSelector(selectIssuesShown)
  return (
    <div className="issues-content" data-flip="region" data-flip-id="issues">
      {shown.kind === "project" ? (
        <ProjectPage key={shown.project} project={shown.project} panes={panes} />
      ) : (
        <div className="issues-inset nessa-inset-panel">
          <InsetContent shown={shown} panes={panes} />
        </div>
      )}
      <AppHomes />
      <KeptPages />
    </div>
  )
}

function InsetContent({
  shown,
  panes,
}: {
  shown: Exclude<ReturnType<typeof selectIssuesShown>, { kind: "project" }>
  panes: ReactNode
}) {
  const dispatch = useDispatch()
  const openThread = useOpenThread(() => undefined)
  const toTab = (project: string, issueId: string) =>
    dispatch(
      isDefaultChannel(project)
        ? issuesActions.allPageShown({ project, issueId })
        : issuesActions.taskTabOpened({ project, issueId }),
    )
  if (shown.kind === "all") {
    return (
      <AllIssuesView
        onOpenPage={(at, issueId, inTab) =>
          inTab
            ? toTab(at, issueId)
            : dispatch(issuesActions.allPageShown({ project: at, issueId }))
        }
        onOpenThread={openThread}
      />
    )
  }
  if (shown.kind === "page") {
    return (
      <IssuesView
        key={shown.project}
        project={shown.project}
        page={shown.issueId}
        onOpenPage={(issueId, inTab) =>
          inTab
            ? toTab(shown.project, issueId)
            : dispatch(issuesActions.allPageShown({ project: shown.project, issueId }))
        }
        onClosePage={() => dispatch(issuesActions.allShown())}
        onOpenThread={openThread}
      />
    )
  }
  if (shown.kind === "projects") return <ProjectsPage />
  return <div className="issues-panes">{panes}</div>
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
  viewer = "owner",
  nameOf,
  whose,
  away = false,
  onRefused,
}: {
  project: string
  page: string | null
  onOpenPage: OpenIssue
  onClosePage: () => void
  onOpenThread: (threadId: string) => void
  viewer?: Viewer
  nameOf?: (personId: string) => string
  whose?: string
  away?: boolean
  onRefused?: (issueId: string, error: unknown) => void
}) {
  useFollowProject(project, onRefused)
  const own = offers("issue", viewer).own
  const lastPage = useRef<string | null>(null)
  if (page) lastPage.current = page
  const issues = useIssues()
  const dispatch = useDispatch()
  const copy = useCopy(project)
  const source = useIssuesSelector((state) => selectSourceKind(state, project))
  const seen = useIssuesSelector((state) => selectProjectSource(state, project))
  const live =
    own &&
    !away &&
    !page &&
    copy.phase === "live" &&
    seen &&
    seen !== "unreadable" &&
    seen.kind === "provider" &&
    seen.availableProvider
      ? seen
      : undefined
  const provider = useProviderCards(project, copy.feed, live)
  const offered = provider.board?.issues
  const external = useMemo(
    () => (offered === undefined ? undefined : providerOnly(offered, copy)),
    [offered, copy],
  )
  const partial = source === "provider" && (!provider.board || provider.board.more)
  const fromProvider = (id: string) =>
    offered?.some((card) => card.issueId === id) ?? false
  const open: OpenIssue = (id, tab) => {
    if (fromProvider(id)) provider.inspect(id)
    else onOpenPage(id, tab)
  }
  const tracked = source === "github"
  const known = source === "nessa" || source === "github"
  const [mode, setMode] = useState<"list" | "board">("list")
  const [tab, setTab] = useState<IssueTab>("active")
  const [query, setQuery] = useState("")
  const [peek, setPeek] = useState<string | null>(null)
  const [picking, setPicking] = useState<string | null>(null)
  const setCreating = (open: boolean) =>
    dispatch(open ? issuesActions.newTaskAsked() : issuesActions.newTaskClosed())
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
    () =>
      listRows([...boardCards(copy), ...(external ?? [])], {
        tab,
        query,
        status: (card) => ("native" in card ? card.status : status(card)),
        waiting: (card) => !("native" in card) && waiting(card),
      }),
    [copy, tab, query, status, waiting, external],
  )
  const counts = useMemo(
    () =>
      tabCounts([
        ...boardCards(copy).map((card) => shownStatus(copy, card)),
        ...(external ?? []).map((card) => card.status),
      ]),
    [copy, external],
  )
  const order = useMemo(
    () =>
      listOrder(rows.filter((row) => row.kind === "group" || !("native" in row.card))),
    [rows],
  )
  const noLocalCards = boardCards(copy).length === 0
  const empty = noLocalCards && !external?.length
  const noRows = showing === "list" && rows.length === 0
  const unavailable = tasksUnavailable(copy)
  const words = waitingWords(copy)
  const canCreate = useCanCreate(project) && own
  const asking = useNewTask(issues.available && own ? project : null)
  const said = (next: () => void) => () => {
    if (ownNotice) dispatch(issuesActions.noticeSeen({ project, id: ownNotice.id }))
    next()
  }

  if (!issues.available) {
    return (
      <div className="issues-view issues-view-empty">
        <EmptyState
          title="No tasks here"
          description="This window is not connected to a gateway that keeps tasks."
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
      <IssuePage
        crumb="Tasks"
        backLabel="Back to the tasks"
        number={card?.number}
        onBack={onClosePage}
        steps={{ at, total: order.length, step }}
        pageRef={holdFocus}
        onKeyDown={(event) => {
          if (!typedOutsideAField(event)) return
          if (event.key === "j") step(1)
          else if (event.key === "k") step(-1)
          else if (event.key === "Escape") onClosePage()
          else return
          event.preventDefault()
        }}
        notice={
          ownNotice ? (
            <div className="issues-status" aria-live="polite">
              <span className="issues-notice" data-notice={ownNotice.code ?? "lost"}>
                {ownNotice.text ?? refusalText(ownNotice.code)}
              </span>
            </div>
          ) : null
        }
      >
        <IssueDetail
          key={page}
          project={project}
          issueId={page}
          variant="page"
          viewer={viewer}
          nameOf={nameOf}
          whose={whose}
          away={away}
          onOpenThread={onOpenThread}
          onOpenIssue={onOpenPage}
          onRefused={onRefused ? (error) => onRefused(page, error) : undefined}
        />
      </IssuePage>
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
      boardCards(copy)
        .filter((card) => matches(card, query))
        .map((card) => [card.issueId, card]),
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
      <div className="issues-tabs-row">
        {showing === "list" ? (
          <Tabs value={tab} onValueChange={(value) => setTab(value as IssueTab)}>
            <TabsList aria-label="Which tasks" className="issues-tabs">
              {issueTabs.map((each) => (
                <TabsTrigger key={each.id} value={each.id} className="issues-tab">
                  {each.label}
                  {!partial ? (
                    <span className="issues-count nessa-count">{counts[each.id]}</span>
                  ) : null}
                </TabsTrigger>
              ))}
            </TabsList>
          </Tabs>
        ) : null}
        <span className="issues-spacer" />
        <SegmentedControl
          aria-label="Show tasks as"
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
          aria-label="Search tasks"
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
        {live ? (
          <Button
            size="30"
            variant="plain"
            disabled={!!provider.pending}
            onClick={provider.failed === "reviews" ? provider.reload : provider.sync}
          >
            {provider.pending
              ? "Reading…"
              : provider.failed === "reviews"
                ? "Reload tasks"
                : provider.board?.more
                  ? "Load next page"
                  : "Sync tasks"}
          </Button>
        ) : null}
        {canCreate ? (
          <Button
            variant="inverse"
            size="30"
            press="scale"
            className="issues-new-button"
            onClick={said(() => setCreating(true))}
          >
            <DesktopIcon name="add" />
            New task
          </Button>
        ) : null}
      </div>
      <div className="issues-status" aria-live="polite">
        {source === "provider" && copy.phase === "live" ? (
          <span>
            {provider.failed === "reviews"
              ? "No review details available."
              : provider.failed
                ? "Provider unavailable. Try syncing again."
                : live
                  ? provider.board?.more
                    ? "Read-only · Partial results"
                    : "Read-only"
                  : "Provider unavailable."}
          </span>
        ) : null}
        {words ? <span className="issues-phase">{words}</span> : null}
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
        {noLocalCards && unavailable ? (
          <EmptyState
            title="Tasks are unavailable"
            description="Couldn’t open this gateway’s tasks. Retrying."
          />
        ) : noLocalCards && copy.phase !== "live" ? null : partial &&
          (empty || noRows) ? (
          <EmptyState
            title={
              provider.board?.more
                ? "No matches in loaded tasks"
                : provider.failed === "reviews"
                  ? "Reload to see your tasks"
                  : !live || provider.failed
                    ? "Tasks unavailable"
                    : provider.pending
                      ? "Reading tasks…"
                      : "Sync to see provider tasks"
            }
            description={
              provider.board?.more ? "Load the next page to see more tasks." : undefined
            }
          />
        ) : empty ? (
          <EmptyState
            media={<EmptyArt scene="tasks" />}
            title="No tasks yet"
            description={tracked ? "Open issues on GitHub show up here." : undefined}
          />
        ) : showing === "board" ? (
          <IssuesBoard
            project={project}
            partial={partial}
            copy={boardCopy}
            providerCards={(external ?? []).filter((card) => matches(card, query))}
            tracked={tracked}
            known={known && own}
            onMove={move}
            onOpen={open}
          />
        ) : noRows ? (
          <NoRows query={query} />
        ) : (
          <IssuesList
            partial={partial}
            projectOf={() => project}
            rows={rows}
            pending={(issueId) => Object.hasOwn(copy.pending, issueId)}
            onOpen={open}
            onPeek={(id) => (fromProvider(id) ? open(id) : setPeek(id))}
            startAt={lastPage.current}
          />
        )}
      </div>
      {provider.detail ? (
        <ProviderDetail
          reviews={provider.reviews}
          discussion={provider.discussion}
          retry={provider.discuss}
          card={provider.detail}
          close={() => provider.inspect("")}
        />
      ) : null}
      {peek ? (
        <IssuePeek
          project={project}
          issueId={peek}
          shown={
            Object.hasOwn(copy.held, peek)
              ? {
                  status: shownStatus(
                    copy,
                    copy.held[peek] as IssueCard,
                  ) as IssueStatusId,
                  number: (copy.held[peek] as IssueCard).number,
                }
              : undefined
          }
          viewer={viewer}
          nameOf={nameOf}
          away={away}
          onClose={() => setPeek(null)}
          onOpenPage={() => onOpenPage(peek)}
          onOpenThread={onOpenThread}
          onOpenIssue={(issueId, inTab) =>
            inTab ? onOpenPage(issueId, true) : setPeek(issueId)
          }
        />
      ) : null}
      {picking ? (
        <ThreadPicker
          project={project}
          onClose={() => setPicking(null)}
          onPick={(lead) => {
            const issueId = picking
            setPicking(null)
            void issues.move(project, { issueId, to: "working", lead })
          }}
        />
      ) : null}
      {asking ? <NewIssue project={project} onClose={() => setCreating(false)} /> : null}
    </div>
  )
}

export function NewIssue({ project, onClose }: { project: string; onClose: () => void }) {
  const issues = useIssues()
  const channels = useWorkspaceSelector((state) => state.workspace.channels)
  const [target, setTarget] = useState(project)
  const startsOn = useWorkspaceSelector((state) =>
    channelStartsOn(state.workspace, target),
  )
  const agents = useWorkspaceSelector(
    (state) => channelOf(state.workspace, target)?.agents,
  )
  const models = useWorkspaceSelector((state) => modelsWhere(state.workspace, target))
  const choices = useMemo(
    () => leadChoices(models, startsOn, agents),
    [models, startsOn, agents],
  )
  const [picked, setLead] = useState<string | null>(null)
  const lead = choiceOrDefault(choices, picked)
  const [prompt, setPrompt] = useState(
    location.hash.includes("place=task")
      ? "Exports should work without a connection."
      : "",
  )
  const [steps, setSteps] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  const [sending, setSending] = useState(false)
  const field = useRef<HTMLTextAreaElement>(null)
  const gatewayId = boardGateway(project)
  const projects = channels.filter(
    (channel) => parseQualifiedId(channel.id).gatewayId === gatewayId,
  )
  const chosen = choices.find((choice) => choice.agent === lead)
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
      if (steps) adopt(issueTitle(asked.text, gateway.bounds), chosen !== undefined)
      const made = await gateway.create({
        project: target,
        title: issueTitle(asked.text, gateway.bounds),
        description: asked.text,
        ...(chosen
          ? steps
            ? { leadSessionId: "steps-task" }
            : { startLead: chosen.start }
          : {}),
      })
      onClose()
      openInMock({
        kind: "task",
        issueId: made.issueId,
        chat: steps && chosen !== undefined,
      })
    } catch (error) {
      setProblem(
        issueRefusal(error) === "session_not_started"
          ? "Its agent could not start, so it was not opened."
          : "It was not opened. Nothing was sent again.",
      )
      setSending(false)
    }
  }
  return (
    <Dialog
      open
      size="lg"
      title="New task"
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
              onChange={(event) => setTarget(event.target.value)}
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
            {chosen ? (
              <span className="issue-agent-mark">
                <AgentMark id={chosen.agent} name={agentName(chosen.agent)} />
              </span>
            ) : null}
            <select
              aria-label="Hand to"
              value={lead}
              onChange={(event) => setLead(event.target.value)}
            >
              {choices.map((choice) => (
                <option key={choice.agent} value={choice.agent}>
                  {agentName(choice.agent)}
                </option>
              ))}
              <option value={nobody}>Nobody yet</option>
            </select>
            <DesktopIcon name="chevronDown" className="issues-chip-caret" />
          </label>
          <KeepToSteps on={steps} onChange={setSteps} />
          <span className="issues-spacer" />
          <Button type="button" variant="tinted" size="30" onClick={onClose}>
            Cancel
          </Button>
          <Button
            type="submit"
            variant="inverse"
            size="30"
            press="scale"
            disabled={sending || prompt.trim().length === 0}
          >
            Create task
          </Button>
        </div>
      </form>
    </Dialog>
  )
}
