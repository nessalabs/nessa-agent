/**
 * One issue, as the mock draws it: a meta line, the title, a row of its
 * properties, the thread that leads it (and those helping), the description,
 * and its Comments or Activity on a rail, with a box to comment. The peek and
 * the issue page both draw it. What it shows comes from the slice's detail
 * for the issue, which the feed follower keeps as new as the card (rule 9);
 * older entries the person asks for are read once and kept here, since
 * entries are never changed.
 */
import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Kbd } from "@nessa-ui/react/kbd"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { ReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { issueRefusal, type IssueCard, type IssueEntry } from "@nessa/client"
import { useDispatch } from "react-redux"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { openSession } from "../../workspace/adapters/store/commands"
import { parseQualifiedId, qualifyEntityId } from "../../workspace/model/gateway-id"
import { agentName, agentOf } from "../../workspace/model/workspace-index"
import { refusalText, statusLabels, type IssueStatusId } from "../model/board"
import { issueText, tooLongText } from "../model/issue-text"
import { issuesActions, selectProjectCopy } from "../adapters/store/issues-slice"
import { useAge, useLead } from "./issue-card"
import { GithubMark, PriorityMark, StatusRing, priorityLabels } from "./issue-glyphs"
import { useIssues } from "./issues-context"
import { ThreadPicker } from "./thread-picker"

function useCopy(project: string) {
  return useWorkspaceSelector((state) =>
    selectProjectCopy(
      state as unknown as Parameters<typeof selectProjectCopy>[0],
      project,
    ),
  )
}

/** Holds a detail open for as long as the calling view is on screen. */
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

type Sessions = Record<string, { title: string; model: Parameters<typeof agentOf>[0] }>

/** Who wrote an entry, and the thread it was written in, as the mock names them. */
function authorOf(project: string, entry: IssueEntry, sessions: Sessions) {
  if (entry.author.kind === "person")
    return { name: "You", thread: undefined, seed: "person" }
  if (entry.author.kind === "tracker")
    return { name: "GitHub", thread: undefined, seed: "tracker:github" }
  const id = qualifyEntityId(parseQualifiedId(project).gatewayId, entry.author.id)
  const session = Object.hasOwn(sessions, id) ? sessions[id] : undefined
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
}: {
  project: string
  issueId: string
  variant: "peek" | "page"
  onOpenThread: (threadId: string) => void
}) {
  useIssueDetail(project, issueId)
  const copy = useCopy(project)
  const card = Object.hasOwn(copy.held, issueId) ? copy.held[issueId] : undefined
  const detail = Object.hasOwn(copy.details, issueId) ? copy.details[issueId] : undefined
  const data = detail?.data
  const channel = useWorkspaceSelector((state) =>
    state.workspace.channels.find((candidate) => candidate.id === project),
  )
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions) as Sessions
  const [view, setView] = useState<"comments" | "activity">("comments")
  const [earlier, setEarlier] = useState<{
    readonly entries: readonly IssueEntry[]
    readonly more: boolean
    /** The newest page these were read before: they join only that page. */
    readonly before: readonly IssueEntry[] | undefined
  }>({ entries: [], more: false, before: undefined })
  const [reading, setReading] = useState(false)
  const issues = useIssues()
  const opened = useAge(card?.createdAt ?? 0)
  if (!card)
    return <p className="issue-detail-gone">This issue is not on the board any more.</p>
  const newest = data?.entries ?? []
  // Earlier entries are kept while they still join the newest page; a re-read
  // that moved the page on would leave a hole between them, so they go and
  // the person asks for them again.
  const joined = earlier.before === data?.entries
  const held = joined ? earlier.entries : []
  const seen = new Set(newest.map((entry) => entry.entryId))
  const entries = [...held.filter((entry) => !seen.has(entry.entryId)), ...newest]
  const more = joined && held.length > 0 ? earlier.more : (data?.moreEntries ?? false)
  const comments = entries.filter((entry) => entry.kind === "comment")
  const listed = view === "comments" ? comments : entries
  const shown = variant === "peek" ? listed.slice(-6) : listed
  const parent = card.parentId
    ? Object.values(copy.held).find((each) => each.issueId === card.parentId)
    : undefined
  const openedBy =
    card.createdBy.kind === "person"
      ? "you"
      : card.createdBy.kind === "tracker"
        ? "GitHub"
        : authorOf(project, { author: card.createdBy } as IssueEntry, sessions).name
  const showEarlier = async () => {
    const before = entries[0]?.entryId
    const gateway = issues.gateway(project)
    if (!before || !gateway || reading) return
    const page = data?.entries
    setReading(true)
    try {
      const answer = await gateway.read(issueId, { before })
      setEarlier({
        entries: [...answer.entries, ...held],
        more: answer.moreEntries,
        before: page,
      })
    } catch {
      // Nothing changed; the button stays for another try.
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
        <span className="issue-meta-number">#{card.number}</span>
        <span aria-hidden="true">·</span>
        <span>{channel?.name ?? "Issues"}</span>
        <span aria-hidden="true">·</span>
        <span>
          opened by {openedBy} {opened === "now" ? "just now" : `${opened} ago`}
        </span>
        {parent ? (
          <>
            <span aria-hidden="true">·</span>
            <span>
              part of <span className="issue-meta-ref">#{parent.number}</span>
            </span>
          </>
        ) : null}
      </p>
      <h2 className="issue-detail-title">{card.title}</h2>
      <Properties card={card} />
      <Owner project={project} card={card} onOpenThread={onOpenThread} />
      <Description data={data} clamp={variant === "page"} />
      {card.childCount > 0 ? (
        <p className="issue-subs-line">
          <strong>Sub-issues</strong>
          <span>{card.childCount}</span>
        </p>
      ) : null}
      <section
        className="issue-activity"
        aria-label={view === "comments" ? "Comments" : "Activity"}
      >
        <header className="issue-activity-head">
          <h3>
            {view === "comments" ? "Comments" : "Activity"}
            <span className="issues-count">
              {view === "comments" ? comments.length : entries.length}
            </span>
          </h3>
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
            <p className="issue-detail-quiet issue-timeline-empty">
              {view === "comments" ? "No comments yet." : "Nothing has happened yet."}
            </p>
          ) : (
            shown.map((entry) => (
              <TimelineEntry
                key={entry.entryId}
                project={project}
                issueId={issueId}
                entry={entry}
                sessions={sessions}
                onOpenThread={onOpenThread}
              />
            ))
          )}
          <LiveLine project={project} card={card} />
        </div>
        <CommentBox project={project} issueId={issueId} />
      </section>
    </article>
  )
}

function Properties({ card }: { card: IssueCard }) {
  const github = card.external.filter((link) => link.source === "github")
  return (
    <div className="issue-props">
      <span className="issue-prop">
        <StatusRing status={card.status} />
        {statusLabels[card.status as IssueStatusId]}
      </span>
      {card.priority !== "none" ? (
        <span className="issue-prop">
          <PriorityMark priority={card.priority} />
          {priorityLabels[card.priority]}
        </span>
      ) : null}
      {card.labels.length > 0 ? (
        <span className="issue-prop">
          <DesktopIcon name="tag" className="issue-prop-icon" />
          {card.labels.join(", ")}
        </span>
      ) : null}
      {github.length > 0 ? (
        <span className="issue-prop">
          <GithubMark />
          {github[0]?.reference.replace(/^.*#/, "#")}
          {github.length > 1 ? (
            <span className="issue-prop-more">+{github.length - 1}</span>
          ) : null}
        </span>
      ) : null}
    </div>
  )
}

/** The thread that leads the issue, those helping, and Hand off. */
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
  const gatewayId = parseQualifiedId(project).gatewayId
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions) as Sessions &
    Record<string, { now?: string; status: string }>
  const [picking, setPicking] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  const session =
    lead.threadId && Object.hasOwn(sessions, lead.threadId)
      ? sessions[lead.threadId]
      : undefined
  const handOff = async (threadId: string) => {
    setPicking(false)
    setProblem(null)
    if (card.status === "todo" || card.status === "backlog") {
      const made = await issues.move(project, {
        issueId: card.issueId,
        to: "working",
        threadId,
      })
      if (made.made === "refused") setProblem(made.reason)
      else if (made.made === "not-movable") setProblem(refusalText("not_movable"))
      return
    }
    const gateway = issues.gateway(project)
    if (!gateway) return
    try {
      await gateway.handOff({ issue: card.issueId, version: card.version, threadId })
    } catch (error) {
      setProblem(refusalText(issueRefusal(error)))
    }
  }
  const helpers = card.helpers.map((helper) => {
    const id = qualifyEntityId(gatewayId, helper.threadId)
    const helping = Object.hasOwn(sessions, id) ? sessions[id] : undefined
    return { id, session: helping }
  })
  return (
    <section
      className="issue-owner"
      aria-label="Who is on it"
      data-has-helpers={helpers.length > 0 || undefined}
    >
      {lead.threadId ? (
        <div className="issue-owner-lead">
          <RandomAvatar
            className="issue-owner-avatar"
            seed={lead.threadId}
            name={lead.title ?? "Lead thread"}
            data-working={lead.state === "working" || undefined}
          />
          <div className="issue-owner-text">
            <span className="issue-owner-name">
              {session ? agentName(agentOf(session.model)) : "Lead thread"}
              <span className="issue-owner-role">Lead</span>
              {lead.state === "working" ? (
                <span className="issue-owner-state">working</span>
              ) : lead.state === "waiting" ? (
                <span className="issue-owner-state" data-ask>
                  waiting on you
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
          <Button variant="plain" size="28" onClick={() => setPicking(true)}>
            Hand off
          </Button>
        </div>
      ) : (
        <div className="issue-owner-lead issue-owner-none">
          <span>No one is on this yet.</span>
          <Button variant="plain" size="28" onClick={() => setPicking(true)}>
            Hand off
          </Button>
        </div>
      )}
      {helpers.length > 0 ? (
        <ul className="issue-helpers">
          {helpers.map((helper) => (
            <li key={helper.id} className="issue-helper">
              <RandomAvatar
                className="issue-avatar"
                seed={helper.id}
                name={helper.session?.title ?? "Helper"}
              />
              <span className="issue-helper-name">
                {helper.session ? agentName(agentOf(helper.session.model)) : "Helper"}
                <span aria-hidden="true"> · </span>
                {helper.session?.title ?? "A thread"}
              </span>
              <span className="issue-helper-now">{helper.session?.now ?? ""}</span>
              <Button variant="plain" size="24" onClick={() => onOpenThread(helper.id)}>
                Open
              </Button>
            </li>
          ))}
        </ul>
      ) : null}
      {problem ? <p className="issue-detail-quiet">{problem}</p> : null}
      {picking ? (
        <ThreadPicker
          project={project}
          onClose={() => setPicking(false)}
          onPick={(threadId) => void handOff(threadId)}
        />
      ) : null}
    </section>
  )
}

/** The description, clamped on the page with a way to read it whole. */
function Description({
  data,
  clamp,
}: {
  data: { description: string; descriptionCut?: boolean } | undefined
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
  if (text.length === 0) return <p className="issue-detail-quiet">No description.</p>
  return (
    <section className="issue-description-wrap" aria-label="Description">
      <div
        ref={box}
        className="issue-detail-description"
        data-clamped={(clamp && long && !open) || undefined}
      >
        <ReplyMarkdown>{text}</ReplyMarkdown>
      </div>
      {data.descriptionCut ? (
        <p className="issue-detail-quiet">Cut here. GitHub has the whole description.</p>
      ) : null}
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

/** "Claude is working · what it is doing", while the lead thread runs. */
function LiveLine({ project, card }: { project: string; card: IssueCard }) {
  const lead = useLead(project, card)
  const session = useWorkspaceSelector((state) =>
    lead.threadId && Object.hasOwn(state.workspace.sessions, lead.threadId)
      ? state.workspace.sessions[lead.threadId]
      : undefined,
  )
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
  opened: "opened this issue",
  statusChanged: "moved this",
  priorityChanged: "set the priority",
  titleChanged: "renamed this",
  descriptionChanged: "edited the description",
  labelsChanged: "changed the labels",
  parentChanged: "moved this under another issue",
  handedTo: "handed it to a thread",
  leadRemoved: "took the lead back",
  helperAdded: "added a helper",
  helperRemoved: "removed a helper",
  linked: "linked",
  unlinked: "unlinked",
  subIssueOpened: "opened a sub-issue",
}

function TimelineEntry({
  project,
  issueId,
  entry,
  sessions,
  onOpenThread,
}: {
  project: string
  issueId: string
  entry: IssueEntry
  sessions: Sessions
  onOpenThread: (threadId: string) => void
}) {
  const who = authorOf(project, entry, sessions)
  const when = useAge(entry.at)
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
          <strong>{who.name}</strong> {changeWords[event.change] ?? event.change}
          {moved ? (
            <>
              {" "}
              from{" "}
              <strong>
                {statusLabels[event.from as IssueStatusId] ?? event.from}
              </strong>{" "}
              to <strong>{statusLabels[event.to as IssueStatusId] ?? event.to}</strong>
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
    <div className="issue-comment">
      <RandomAvatar className="issue-comment-avatar" seed={who.seed} name={who.name} />
      <div className="issue-comment-box-body" data-intent={intent}>
        <header className="issue-comment-head">
          <strong>{who.name}</strong>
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
              {intentWords[intent] ?? intent}
            </span>
          ) : null}
          <span className="issue-entry-time">{when}</span>
        </header>
        <div className="issue-comment-text">
          {entry.bodyCut ? (
            <WholeComment
              project={project}
              issueId={issueId}
              entryId={entry.entryId}
              preview={entry.body ?? ""}
            />
          ) : (
            <ReplyMarkdown>{entry.body ?? ""}</ReplyMarkdown>
          )}
        </div>
      </div>
    </div>
  )
}

/**
 * A comment the timeline holds only the start of: the rest is read when the
 * person asks for it, once, and the preview stays if the read fails.
 */
function WholeComment({
  project,
  issueId,
  entryId,
  preview,
}: {
  project: string
  issueId: string
  entryId: string
  preview: string
}) {
  const issues = useIssues()
  const [whole, setWhole] = useState<
    | { state: "cut" }
    | { state: "reading" }
    | { state: "read"; text: string }
    | { state: "failed" }
  >({ state: "cut" })
  const read = async () => {
    const gateway = issues.gateway(project)
    if (!gateway || whole.state === "reading") return
    setWhole({ state: "reading" })
    try {
      const answer = await gateway.readText({ issue: issueId, entryId, field: "body" })
      setWhole({ state: "read", text: answer.text })
    } catch {
      setWhole({ state: "failed" })
    }
  }
  if (whole.state === "read") return <ReplyMarkdown>{whole.text}</ReplyMarkdown>
  return (
    <>
      <ReplyMarkdown>{preview}</ReplyMarkdown>
      <p className="issue-detail-quiet">
        {whole.state === "failed" ? "The rest could not be read. " : null}
        <Button
          variant="plain"
          size="24"
          disabled={whole.state === "reading"}
          onClick={() => void read()}
        >
          {whole.state === "reading" ? "Reading…" : "Show the rest"}
        </Button>
      </p>
    </>
  )
}

function CommentBox({ project, issueId }: { project: string; issueId: string }) {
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
      await gateway.comment({ issue: issueId, body: written.text })
      setText("")
    } catch (error) {
      // Not sent again: if it landed, the timeline shows it.
      setProblem(
        issueRefusal(error)
          ? refusalText(issueRefusal(error))
          : "The gateway did not answer. Check the timeline before sending again.",
      )
    } finally {
      setSending(false)
    }
  }
  return (
    <form
      className="issue-comment-box"
      onSubmit={(event) => {
        event.preventDefault()
        void send()
      }}
    >
      <textarea
        aria-label="Leave a comment"
        placeholder="Leave a comment…"
        value={text}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
            event.preventDefault()
            void send()
          }
        }}
      />
      <div className="issue-comment-actions">
        {problem ? <span className="issue-comment-problem">{problem}</span> : null}
        <Kbd className="issue-kbd">⌘↵</Kbd>
        <Button
          type="submit"
          variant="inverse"
          size="28"
          press="scale"
          disabled={sending || text.trim().length === 0}
        >
          Comment
        </Button>
      </div>
    </form>
  )
}

/** Opens a thread's session in the window's panes. */
export function useOpenThread(onShown: () => void) {
  const dispatch = useDispatch()
  return (threadId: string) => {
    dispatch(openSession({ sessionId: threadId }))
    onShown()
  }
}
