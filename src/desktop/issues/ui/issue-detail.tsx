import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { SpeakButton, useSpokenBox } from "../../dictation"
import { QuietNote } from "../../ui/quiet-note"
import { useThread, useThreadOf, type ThreadOf } from "./threads"
import { boardGateway } from "../model/board-key"
import { appActorName } from "../model/app-actor"
import { Button } from "@nessa-ui/react/button"
import { DescriptionCut, IssueComment, WholeComment } from "./issue-texts"
import { Meter } from "@nessa-ui/react/meter"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { issueRefusal, type IssueCard, type IssueEntry } from "@nessa/client/internal"
import { useDispatch } from "react-redux"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { sharedHere, useSharePeople } from "../../workspace/ui/share-people"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { openSession } from "../../workspace/adapters/store/commands"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import {
  agentName,
  agentOf,
  type ModelRef,
  type PlanProgress,
} from "../../workspace/model/workspace-index"
import { refusalText, statusLabels } from "../model/board"
import { issueText, tooLongText } from "../model/issue-text"
import { withDecidedRows, type DecidedRow } from "../model/question-entry"
import { issuesActions, selectProjectCopy } from "../adapters/store/issues-store"
import { joinedPages } from "../model/timeline-pages"
import { offers, type Viewer } from "../../workspace/model/viewer"
import { useAge, useLead } from "./issue-card"
import { planShare, runTime } from "../model/run-time"
import { useNow } from "../../../clock"
import { NeedsYouMark, PriorityMark, StatusRing, priorityLabels } from "./issue-glyphs"
import { GithubChip } from "./sections/github-chip"
import { IssueMarkdown } from "./issue-markdown"
import {
  IssueAnswering,
  QuestionEntry,
  useOwnWordsAnswer,
  useDecidedRows,
} from "./sections/question-entry"
import { SubIssues } from "./sections/sub-issues"
import { ProviderSlotHere } from "./provider-slot"
import { useIssues } from "./issues-context"
import type { LeadPick } from "../application/ports"
import { ThreadPicker } from "./thread-picker"
import { ThreadAvatar } from "./thread-avatar"
import { inNewTab, type OpenIssue } from "./open-issue"
import { TaskSteps } from "../../steady/steady"
import { madeTitle } from "../../steady/run"
import "./issues.css"

function useCopy(project: string) {
  return useWorkspaceSelector((state) =>
    selectProjectCopy(
      state as unknown as Parameters<typeof selectProjectCopy>[0],
      project,
    ),
  )
}

function said(
  table: Readonly<Record<string, string>>,
  key: string | undefined,
): string | undefined {
  return key !== undefined && Object.hasOwn(table, key) ? table[key] : undefined
}

export function useIssueDetail(project: string, issueId: string | null) {
  const dispatch = useDispatch()
  const issues = useIssues()
  useEffect(() => {
    if (!issueId) return
    dispatch(issuesActions.detailOpened({ project, issueId }))
    issues.look(project)
    return () => void dispatch(issuesActions.detailClosed({ project, issueId }))
  }, [dispatch, issues, project, issueId])
}

function authorOf(
  project: string,
  entry: IssueEntry,
  threadOf: ThreadOf,
  nameOf?: (personId: string) => string,
) {
  if (entry.author.kind === "person")
    return {
      name: nameOf?.(entry.author.id) ?? "You",
      thread: undefined,
      seed: `person:${entry.author.id}`,
    }
  if (entry.author.kind === "tracker")
    return { name: "GitHub", thread: undefined, seed: "tracker:github" }
  if (entry.author.kind === "plugin")
    return {
      name: appActorName(entry.author, nameOf),
      thread: undefined,
      seed: `app:${entry.author.id}`,
    }
  const id = qualifyEntityId(boardGateway(project), entry.author.id)
  const session = threadOf(id)
  return {
    name: session ? agentName(agentOf(session.model)) : "A thread",
    thread: session ? { id, title: session.title || "Untitled" } : undefined,
    seed: id,
  }
}

const intentWords: Record<string, string> = {
  plan: "Plan",
  update: "Update",
  question: "Question",
  review: "Review",
  done: "Done",
}

export function IssueDetail({
  project,
  issueId,
  variant,
  onOpenThread,
  onOpenIssue,
  viewer = "owner",
  whose,
  nameOf,
  away = false,
  onRefused,
}: {
  project: string
  issueId: string
  variant: "peek" | "page"
  onOpenThread: (threadId: string) => void
  onOpenIssue: OpenIssue
  viewer?: Viewer
  whose?: string
  nameOf?: (personId: string) => string
  away?: boolean
  onRefused?: (error: unknown) => void
}) {
  useIssueDetail(project, issueId)
  const given = offers("issue", viewer)
  const copy = useCopy(project)
  const card = Object.hasOwn(copy.held, issueId) ? copy.held[issueId] : undefined
  const detail = Object.hasOwn(copy.details, issueId) ? copy.details[issueId] : undefined
  const data = detail?.data
  const channel = useWorkspaceSelector((state) =>
    state.workspace.channels.find((candidate) => candidate.id === project),
  )
  const threadOf = useThreadOf()
  const [view, setView] = useState<"comments" | "activity">("comments")
  const [earlier, setEarlier] = useState<{
    readonly entries: readonly IssueEntry[]
    readonly more: boolean
    readonly boundary: string | undefined
  }>({ entries: [], more: false, boundary: undefined })
  const [reading, setReading] = useState(false)
  const issues = useIssues()
  const opened = useAge(card?.createdAtMs ?? 0)
  const decided = useDecidedRows(project, [...earlier.entries, ...(data?.entries ?? [])])
  if (!card)
    return given.own || data !== undefined ? (
      <p className="issue-detail-gone">This task is not on the board any more.</p>
    ) : (
      <p className="issue-detail-quiet">Reading…</p>
    )
  const newest = data?.entries ?? []
  const { joined, entries } = joinedPages(earlier, newest)
  const held = joined ? earlier.entries : []
  const more = joined && held.length > 0 ? earlier.more : (data?.moreEntries ?? false)
  const comments = entries.filter((entry) => entry.kind === "comment")
  const activity = withDecidedRows(entries, decided)
  const listed =
    view === "comments"
      ? comments.map((entry) => ({ kind: "entry" as const, entry }))
      : activity
  const shown = variant === "peek" ? listed.slice(-6) : listed
  const parent = card.parentId
    ? Object.values(copy.held).find((each) => each.issueId === card.parentId)
    : undefined
  const openedBy =
    card.createdBy.kind === "person"
      ? (nameOf?.(card.createdBy.id) ?? "you")
      : card.createdBy.kind === "tracker"
        ? "GitHub"
        : card.createdBy.kind === "plugin"
          ? appActorName(card.createdBy, nameOf)
          : authorOf(project, { author: card.createdBy } as IssueEntry, threadOf, nameOf)
              .name
  const showEarlier = async () => {
    const before = entries[0]?.entryId
    const gateway = issues.gateway(project)
    if (!before || !gateway || reading) return
    const boundary = held.length > 0 ? earlier.boundary : newest[0]?.entryId
    setReading(true)
    try {
      const answer = await gateway.read(issueId, { before })
      setEarlier({
        entries: [...answer.entries, ...held],
        more: answer.moreEntries,
        boundary,
      })
    } catch {
      return
    } finally {
      setReading(false)
    }
  }
  return (
    <article
      className="issue-detail"
      data-variant={variant}
      aria-label={`#${card.number} ${card.title}`}
    >
      <p className="issue-meta">
        {variant === "peek" ? (
          <>
            <span className="issue-meta-number">#{card.number}</span>
            <span aria-hidden="true">·</span>
          </>
        ) : null}
        <span>{whose ?? channel?.name ?? "Tasks"}</span>
        <span aria-hidden="true">·</span>
        <span>
          opened by {openedBy} {opened === "now" ? "just now" : `${opened} ago`}
        </span>
        {parent && given.own ? (
          <>
            <span aria-hidden="true">·</span>
            <span>
              part of{" "}
              <button
                type="button"
                className="issue-meta-ref"
                onClick={(event) => onOpenIssue(parent.issueId, inNewTab(event))}
              >
                #{parent.number}
              </button>
            </span>
          </>
        ) : null}
      </p>
      <div className="issue-detail-heading">
        <h2 className="issue-detail-title">{card.title}</h2>
        {given.own ? (
          <IssueMenu issueId={issueId} title={`#${card.number} ${card.title}`} />
        ) : null}
      </div>
      <Properties project={project} card={card} own={given.own} />
      {given.own ? (
        <Owner project={project} card={card} onOpenThread={onOpenThread} />
      ) : null}
      <Description
        project={project}
        data={data}
        title={card.title}
        clamp={variant === "page"}
      />
      {card.title === madeTitle ? <TaskSteps /> : null}
      {given.own ? (
        <ProviderSlotHere project={project} issueId={issueId} version={card.revision} />
      ) : null}
      {given.own ? (
        <SubIssues
          project={project}
          card={card}
          variant={variant}
          onOpenIssue={onOpenIssue}
        />
      ) : null}
      <IssueAnswering>
        <section
          className="issue-activity"
          aria-label={view === "comments" ? "Comments" : "Activity"}
        >
          <header className="issue-activity-head">
            <SegmentedControl
              aria-label="Show"
              value={view}
              onValueChange={(value) => setView(value as "comments" | "activity")}
            >
              <SegmentedControlOption value="comments">Comments</SegmentedControlOption>
              <SegmentedControlOption value="activity">Activity</SegmentedControlOption>
            </SegmentedControl>
          </header>
          <div className="issue-timeline">
            {more && variant === "page" ? (
              <div className="issue-timeline-more">
                <span className="issue-rail-dots" aria-hidden="true" />
                <Button
                  variant="plain"
                  size="24"
                  disabled={reading}
                  onClick={() => void showEarlier()}
                >
                  Show earlier
                </Button>
              </div>
            ) : null}
            {data === undefined ? (
              <p className="issue-detail-quiet">Reading…</p>
            ) : shown.length === 0 ? (
              view === "comments" ? null : (
                <p className="issue-detail-quiet issue-timeline-empty">
                  Nothing has happened yet.
                </p>
              )
            ) : (
              shown.map((item) =>
                item.kind === "decided" ? (
                  <DecidedLine key={`decided-${item.row.entryId}`} row={item.row} />
                ) : (
                  <TimelineEntry
                    key={item.entry.entryId}
                    project={project}
                    issueId={issueId}
                    entry={item.entry}
                    threadOf={threadOf}
                    onOpenThread={onOpenThread}
                    own={given.own}
                    nameOf={nameOf}
                  />
                ),
              )
            )}
            {given.own ? <LiveLine project={project} card={card} /> : null}
          </div>
          {given.comment ? (
            <CommentBox
              project={project}
              issueId={issueId}
              onRefused={onRefused}
              away={away}
            />
          ) : away ? null : (
            <QuietNote status={false} data-shared-read-only>
              Read only
            </QuietNote>
          )}
        </section>
      </IssueAnswering>
    </article>
  )
}

function Properties({
  project,
  card,
  own,
}: {
  project: string
  card: IssueCard
  own: boolean
}) {
  return (
    <div className="issue-props">
      <span className="issue-prop">
        <StatusRing status={card.status} />
        {said(statusLabels, card.status) ?? card.status}
      </span>
      {card.priority !== "none" ? (
        <span className="issue-prop">
          <PriorityMark priority={card.priority} />
          {said(priorityLabels, card.priority) ?? card.priority}
        </span>
      ) : null}
      {card.labels.length > 0 ? (
        <span className="issue-prop">
          <DesktopIcon name="tag" className="issue-prop-icon" />
          {card.labels.join(", ")}
        </span>
      ) : null}
      {own ? <GithubChip project={project} card={card} /> : null}
    </div>
  )
}

function Owner({
  project,
  card,
  onOpenThread,
}: {
  project: string
  card: IssueCard
  onOpenThread: (threadId: string) => void
}) {
  const lead = useLead(project, card)
  const issues = useIssues()
  const gatewayId = boardGateway(project)
  const threadOf = useThreadOf()
  const [picking, setPicking] = useState(false)
  const handOffButton = useRef<HTMLButtonElement>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const session = lead.threadId ? threadOf(lead.threadId) : undefined
  const handOff = async (to: LeadPick) => {
    setPicking(false)
    setProblem(null)
    if (card.status === "todo" || card.status === "backlog") {
      const made = await issues.move(project, {
        issueId: card.issueId,
        to: "working",
        lead: to,
      })
      if (made.made === "refused") setProblem(made.reason)
      else if (made.made === "not-movable") setProblem(refusalText("not_movable"))
      return
    }
    const gateway = issues.gateway(project)
    if (!gateway) return
    try {
      await gateway.handOff({ issueId: card.issueId, ifRevision: card.revision, ...to })
    } catch (error) {
      setProblem(refusalText(issueRefusal(error)))
    }
  }
  const helpers = card.helpers.map((helper) => {
    const id = qualifyEntityId(gatewayId, helper.sessionId)
    const helping = threadOf(id)
    return { id, session: helping, state: helperState(helping?.status) }
  })
  const showsRole = helpers.length > 0 || card.childCount > 0
  return (
    <section
      className="issue-owner"
      aria-label="Who is on it"
      data-has-helpers={helpers.length > 0 || undefined}
    >
      {lead.threadId ? (
        <div className="issue-owner-lead">
          <ThreadAvatar
            className="issue-owner-avatar"
            sessionId={lead.threadId}
            name={lead.title ?? "Lead thread"}
            working={lead.state === "working"}
          />
          <div className="issue-owner-text">
            <span className="issue-owner-name">
              {session ? agentName(agentOf(session.model)) : "Lead thread"}
              {showsRole ? <span className="issue-owner-role">Lead</span> : null}
              {lead.state === "working" ? (
                session?.runningSince === undefined ? (
                  <span className="issue-owner-state">Working</span>
                ) : (
                  <RunTime since={session.runningSince} />
                )
              ) : lead.state === "waiting" ? (
                <span className="issue-owner-state" data-ask>
                  Needs you
                </span>
              ) : null}
            </span>
            <span className="issue-owner-thread">{lead.title ?? "A thread"}</span>
          </div>
          <Button
            variant="plain"
            size="28"
            onClick={() => onOpenThread(lead.threadId ?? "")}
          >
            Open thread
          </Button>
        </div>
      ) : (
        <div className="issue-owner-lead issue-owner-none">
          <span>No one is on this yet.</span>
          <Button
            ref={handOffButton}
            variant="inverse"
            size="28"
            onClick={() => setPicking(true)}
          >
            Hand to an agent
          </Button>
        </div>
      )}
      {helpers.length > 0 ? (
        <Helpers helpers={helpers} onOpenThread={onOpenThread} />
      ) : null}
      {problem ? <p className="issue-detail-quiet">{problem}</p> : null}
      {picking ? (
        <ThreadPicker
          project={project}
          onClose={() => {
            setPicking(false)
            requestAnimationFrame(() => handOffButton.current?.focus())
          }}
          onPick={(to) => void handOff(to)}
        />
      ) : null}
    </section>
  )
}

function RunTime({ since }: { since: number }) {
  const now = useNow(1000)
  return (
    <span className="issue-owner-state nessa-count" aria-label="Working">
      {runTime(now - since)}
    </span>
  )
}

function PlanSteps({ plan }: { plan: PlanProgress }) {
  const words = `${plan.completed} of ${plan.total} steps done`
  return (
    <span className="issue-helper-steps" title={words}>
      <Meter
        className="issue-helper-meter"
        tone="good"
        label="Plan steps done"
        value={planShare(plan)}
        valueText={words}
      />
      <span className="nessa-count" aria-hidden="true">
        {plan.completed}/{plan.total}
      </span>
    </span>
  )
}

type HelperState = "needs-you" | "working" | "finished"

type ShownHelper = {
  readonly id: string
  readonly session:
    | {
        readonly title: string
        readonly model: ModelRef
        readonly now?: string
        readonly plan?: PlanProgress
      }
    | undefined
  readonly state: HelperState
}

function helperState(status: string | undefined): HelperState {
  if (status === "needs-you") return "needs-you"
  if (status === "running") return "working"
  return "finished"
}

const helperGroups: readonly { readonly state: HelperState; readonly label: string }[] = [
  { state: "needs-you", label: "Needs you" },
  { state: "working", label: "Working" },
  { state: "finished", label: "Finished" },
]

function Helpers({
  helpers,
  onOpenThread,
}: {
  helpers: readonly ShownHelper[]
  onOpenThread: (threadId: string) => void
}) {
  const [open, setOpen] = useState(false)
  const count = (state: HelperState) =>
    helpers.filter((each) => each.state === state).length
  const parts = helperGroups
    .map(({ state }) => ({ state, count: count(state) }))
    .filter((part) => part.count > 0)
  return (
    <div className="issue-helpers" data-open={open || undefined}>
      <button
        type="button"
        className="issue-helpers-sum"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <span className="issue-helpers-stack" aria-hidden="true">
          {helpers.slice(0, 5).map((helper) => (
            <ThreadAvatar
              key={helper.id}
              sessionId={helper.id}
              name={helper.session?.title ?? "Helper"}
            />
          ))}
        </span>
        <b>
          {helpers.length} {helpers.length === 1 ? "helper" : "helpers"}
        </b>
        <span className="issue-helpers-parts">
          {parts.map((part, index) => (
            <span key={part.state} data-state={part.state}>
              {index > 0 ? <span className="issue-helpers-dot"> · </span> : null}
              {part.count}{" "}
              {part.state === "needs-you"
                ? part.count === 1
                  ? "needs you"
                  : "need you"
                : part.state}
            </span>
          ))}
        </span>
        <span className="issue-helpers-toggle">
          {open ? "Hide" : "Show"}
          <DesktopIcon name={open ? "chevronUp" : "chevronDown"} size={12} />
        </span>
      </button>
      {open
        ? helperGroups.map(({ state, label }) => {
            const group = helpers.filter((each) => each.state === state)
            if (group.length === 0) return null
            return (
              <section key={state} className="issue-helper-group" aria-label={label}>
                <h4 className="issue-helper-label">{label}</h4>
                <ul>
                  {group.map((helper) => (
                    <li key={helper.id} className="issue-helper" data-state={state}>
                      <ThreadAvatar
                        sessionId={helper.id}
                        name={helper.session?.title ?? "Helper"}
                        working={state === "working"}
                      />
                      <span className="issue-helper-name">
                        <b>
                          {helper.session
                            ? agentName(agentOf(helper.session.model))
                            : "Helper"}
                        </b>
                        <span className="issue-helpers-dot"> · </span>
                        {helper.session?.title ?? "A thread"}
                      </span>
                      {state === "needs-you" ? (
                        <span className="issue-helper-ask" title="Needs you">
                          <NeedsYouMark />
                          <span className="sr-only">Needs you</span>
                        </span>
                      ) : (
                        <span />
                      )}
                      {helper.session?.plan ? (
                        <PlanSteps plan={helper.session.plan} />
                      ) : (
                        <span className="issue-helper-now">
                          {state === "working" ? (helper.session?.now?.trim() ?? "") : ""}
                        </span>
                      )}
                      <Button
                        variant="plain"
                        size="24"
                        onClick={() => onOpenThread(helper.id)}
                      >
                        Open
                      </Button>
                    </li>
                  ))}
                </ul>
              </section>
            )
          })
        : null}
    </div>
  )
}

function Description({
  project,
  data,
  title,
  clamp,
}: {
  project: string
  data: { description: string; descriptionCut?: boolean } | undefined
  title: string
  clamp: boolean
}) {
  const box = useRef<HTMLDivElement>(null)
  const [long, setLong] = useState(false)
  const [open, setOpen] = useState(false)
  const text = data?.description ?? ""
  useLayoutEffect(() => {
    const element = box.current
    if (!element || !clamp) return
    setLong(element.scrollHeight > 360)
  }, [text, clamp])
  if (data === undefined) return <p className="issue-detail-quiet">Reading…</p>
  if (text.length === 0 || sameWords(text, title)) return null
  return (
    <section className="issue-description-wrap" aria-label="Description">
      <div
        ref={box}
        className="issue-detail-description"
        data-clamped={(clamp && long && !open) || undefined}
      >
        <IssueMarkdown project={project}>{text}</IssueMarkdown>
      </div>
      <DescriptionCut cut={data.descriptionCut} />
      {clamp && long ? (
        <Button
          variant="plain"
          size="28"
          className="issue-more"
          onClick={() => setOpen(!open)}
        >
          {open ? "Show less" : "Show full description"}
        </Button>
      ) : null}
    </section>
  )
}

function sameWords(description: string, title: string): boolean {
  const words = (text: string) =>
    text
      .trim()
      .replace(/\s+/g, " ")
      .replace(/[.!?]$/, "")
  return words(description) === words(title)
}

function LiveLine({ project, card }: { project: string; card: IssueCard }) {
  const lead = useLead(project, card)
  const session = useThread(lead.threadId)
  if (lead.state !== "working" || !session) return null
  return (
    <p className="issue-live">
      <span className="issue-rail-dot" data-working aria-hidden="true" />
      <strong>{agentName(agentOf(session.model))}</strong> is working
      {session.now?.trim() ? (
        <span className="issue-live-now"> · {session.now}</span>
      ) : null}
    </p>
  )
}

const changeWords: Record<string, string> = {
  opened: "opened this task",
  statusChanged: "moved this",
  priorityChanged: "set the priority",
  titleChanged: "renamed this",
  descriptionChanged: "edited the description",
  labelsChanged: "changed the labels",
  parentChanged: "moved this under another task",
  handedTo: "handed it to a thread",
  leadRemoved: "took the lead back",
  helperAdded: "added a helper",
  helperRemoved: "removed a helper",
  linked: "linked",
  unlinked: "unlinked",
  subIssueOpened: "opened a sub-task",
}

function DecidedLine({ row }: { row: DecidedRow }) {
  const when = useAge(row.atMs ?? 0)
  return (
    <div className="issue-event" data-change="decided">
      <span className="issue-rail-dot" aria-hidden="true" />
      <p className="issue-event-line">
        <strong>{row.auto ? "Auto-pick" : "You"}</strong>{" "}
        {row.auto ? "picked" : "decided"} <strong>{row.answer}</strong>
      </p>
      <span className="issue-entry-time">
        {row.atMs === undefined || when === "now" ? "now" : when}
      </span>
    </div>
  )
}

function TimelineEntry({
  project,
  issueId,
  entry,
  threadOf,
  onOpenThread,
  own,
  nameOf,
}: {
  project: string
  issueId: string
  entry: IssueEntry
  threadOf: ThreadOf
  onOpenThread: (threadId: string) => void
  own: boolean
  nameOf: ((personId: string) => string) | undefined
}) {
  const who = authorOf(project, entry, threadOf, nameOf)
  const when = useAge(entry.atMs)
  const issues = useIssues()
  const readWhole = async (entryId: string) => {
    const gateway = issues.gateway(project)
    if (!gateway) throw new Error("issues are not connected")
    return (await gateway.readText({ issueId, entryId, field: "body" })).text
  }
  if (entry.kind === "event" && entry.event) {
    const event = entry.event as {
      change: string
      from?: string
      to?: string
      reference?: string
    }
    const moved = event.change === "statusChanged" && event.from && event.to
    return (
      <div className="issue-event" data-change={event.change}>
        <span className="issue-rail-dot" aria-hidden="true" />
        <p className="issue-event-line">
          <strong>{who.name}</strong> {said(changeWords, event.change) ?? event.change}
          {moved ? (
            <>
              {" "}
              from <strong>{said(statusLabels, event.from) ?? event.from}</strong> to{" "}
              <strong>{said(statusLabels, event.to) ?? event.to}</strong>
            </>
          ) : event.reference ? (
            ` ${event.reference}`
          ) : null}
        </p>
        <span className="issue-entry-time">{when}</span>
      </div>
    )
  }
  const intent = entry.intent && entry.intent !== "note" ? entry.intent : undefined
  return (
    <IssueComment
      seed={who.seed}
      name={who.name}
      intent={intent}
      head={
        <>
          {who.thread ? (
            <span className="issue-comment-in">
              in{" "}
              <button
                type="button"
                className="issue-comment-thread"
                onClick={() => onOpenThread(who.thread?.id ?? "")}
              >
                {who.thread.title}
              </button>
            </span>
          ) : null}
          {intent ? (
            <span className="issue-entry-intent" data-intent={intent}>
              {said(intentWords, intent) ?? intent}
            </span>
          ) : null}
          <span className="issue-entry-time">{when}</span>
        </>
      }
      after={
        entry.decision && own ? (
          <QuestionEntry
            project={project}
            issueId={issueId}
            entry={entry}
            decision={entry.decision}
            onOpenThread={onOpenThread}
          />
        ) : null
      }
    >
      {entry.bodyCut ? (
        <WholeComment
          preview={entry.body ?? ""}
          read={() => readWhole(entry.entryId)}
          render={(text) => <IssueMarkdown project={project}>{text}</IssueMarkdown>}
        />
      ) : (
        <IssueMarkdown project={project}>{entry.body ?? ""}</IssueMarkdown>
      )}
    </IssueComment>
  )
}

function CommentBox({
  project,
  issueId,
  onRefused,
  away,
}: {
  project: string
  issueId: string
  onRefused: ((error: unknown) => void) | undefined
  away: boolean
}) {
  const own = useOwnWordsAnswer()
  const comment = useComment(project, issueId, onRefused)
  if (away) return null
  return own ? <AnswerBox own={own} /> : <PlainCommentBox comment={comment} />
}

function AnswerBox({ own }: { own: NonNullable<ReturnType<typeof useOwnWordsAnswer>> }) {
  const field = useRef<HTMLTextAreaElement>(null)
  useLayoutEffect(() => field.current?.focus(), [])
  const spoken = useSpokenBox({
    name: "an answer",
    about: own.askId,
    text: own.text,
    onText: own.write,
    field,
    isSending: own.sending,
  })
  const ready =
    own.text.trim().length > 0 && !own.sending && !own.unsure && !spoken.isLive
  const send = () => {
    if (ready) void own.send()
    else if (own.text.trim().length === 0) field.current?.focus()
  }
  return (
    <form
      className="issue-comment-box"
      data-answering=""
      onSubmit={(event) => {
        event.preventDefault()
        send()
      }}
    >
      <p className="issue-comment-answering">
        <span>
          Answering <strong>{own.agent}</strong> in your own words
        </span>
        <Button variant="plain" size="24" disabled={own.sending} onClick={own.cancel}>
          Cancel
        </Button>
      </p>
      <textarea
        ref={field}
        aria-label={`Answer ${own.agent}`}
        placeholder={`Tell ${own.agent} what to do…`}
        value={spoken.shown}
        readOnly={spoken.isLive}
        disabled={own.sending}
        onChange={(event) => own.write(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault()
            own.cancel()
          }
          if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
            event.preventDefault()
            send()
          }
        }}
      />
      <div className="issue-comment-actions">
        {own.failure ? (
          <span className="issue-comment-problem">{own.failure}</span>
        ) : null}
        <SpeakButton spoken={spoken} />
        <Button
          type="submit"
          variant="inverse"
          size="28"
          press="scale"
          disabled={own.sending || own.unsure || spoken.isLive}
          data-question-own-send=""
        >
          {own.sending ? "Sending" : "Send"}
        </Button>
      </div>
    </form>
  )
}

function useComment(
  project: string,
  issueId: string,
  onRefused: ((error: unknown) => void) | undefined,
) {
  const issues = useIssues()
  const [text, setText] = useState("")
  const [sending, setSending] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  const send = async () => {
    const gateway = issues.gateway(project)
    if (!gateway || sending) return
    const written = issueText(text, gateway.bounds)
    if (written.kind === "empty") return
    if (written.kind === "too-long") {
      setProblem(tooLongText(written))
      return
    }
    setSending(true)
    setProblem(null)
    try {
      await gateway.comment({ issueId: issueId, body: written.text })
      setText((now) => (now === text ? "" : now))
      issues.refresh(project)
    } catch (error) {
      if (issueRefusal(error)) onRefused?.(error)
      setProblem(
        issueRefusal(error)
          ? refusalText(issueRefusal(error))
          : "The gateway did not answer. Check the timeline before sending again.",
      )
    } finally {
      setSending(false)
    }
  }
  return { text, setText, sending, problem, send }
}

function PlainCommentBox({ comment }: { comment: ReturnType<typeof useComment> }) {
  const { text, setText, sending, problem } = comment
  const field = useRef<HTMLTextAreaElement>(null)
  const spoken = useSpokenBox({
    name: "a comment",
    text,
    onText: setText,
    field,
    isSending: sending,
  })
  const send = () => {
    if (text.trim().length === 0) field.current?.focus()
    else void comment.send()
  }
  return (
    <form
      className="issue-comment-box"
      onSubmit={(event) => {
        event.preventDefault()
        send()
      }}
    >
      <textarea
        ref={field}
        aria-label="Leave a comment"
        placeholder="Leave a comment…"
        value={spoken.shown}
        readOnly={spoken.isLive}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
            event.preventDefault()
            send()
          }
        }}
      />
      <div className="issue-comment-actions">
        {problem ? <span className="issue-comment-problem">{problem}</span> : null}
        <SpeakButton spoken={spoken} />
        <Button
          type="submit"
          variant="inverse"
          size="28"
          press="scale"
          disabled={sending || spoken.isLive}
        >
          Comment
        </Button>
      </div>
    </form>
  )
}

export function useOpenThread(onShown: () => void) {
  const dispatch = useDispatch()
  return (threadId: string) => {
    dispatch(openSession({ sessionId: threadId }))
    onShown()
  }
}

function IssueMenu({ issueId, title }: { issueId: string; title: string }) {
  const share = useSharePeople()
  const here = sharedHere(issueId)
  if (!share || here === undefined) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="plain" size="icon-sm" aria-label="Issue actions" data-issue-menu>
          <DesktopIcon name="moreHorizontal" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <MenuItem
          data-share-people
          onSelect={() => share({ kind: "issue", id: here, name: title })}
        >
          <DesktopIcon name="share" />
          Share…
        </MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
