/**
 * One issue beyond its card: the description, the threads on it, the
 * timeline, and a comment box. The peek and the issue page both draw it. What
 * it shows comes from the slice's detail for the issue, which the feed
 * follower keeps as new as the card (rule 9); older entries the person asks
 * for are read once and kept here, since entries are never changed.
 */
import { useEffect, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { ReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import {
  Message,
  MessageAvatar,
  MessageContent,
  MessageHeader,
} from "@nessa-ui/react/message"
import { issueRefusal, type IssueCard, type IssueEntry } from "@nessa/client"
import { useDispatch } from "react-redux"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { openSession } from "../../workspace/adapters/store/commands"
import { parseQualifiedId, qualifyEntityId } from "../../workspace/model/gateway-id"
import { refusalText, statusLabels, type IssueStatusId } from "../model/board"
import { issueText, tooLongText } from "../model/issue-text"
import { issuesActions, selectProjectCopy } from "../adapters/store/issues-slice"
import { useIssues } from "./issues-context"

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

const dayFormat = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric" })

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
  const [earlier, setEarlier] = useState<{
    readonly entries: readonly IssueEntry[]
    readonly more: boolean
    /** The newest page these were read before: they join only that page. */
    readonly before: readonly IssueEntry[] | undefined
  }>({ entries: [], more: false, before: undefined })
  const [reading, setReading] = useState(false)
  const issues = useIssues()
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
  const shown = variant === "peek" ? entries.slice(-20) : entries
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
      <header className="issue-detail-head">
        <span className="issue-number">#{card.number}</span>
        <h2 className="issue-detail-title">{card.title}</h2>
      </header>
      <dl className="issue-detail-props">
        <div>
          <dt>Status</dt>
          <dd>
            <span
              className="issues-column-ring"
              data-status={card.status}
              aria-hidden="true"
            />
            {statusLabels[card.status as IssueStatusId]}
          </dd>
        </div>
        {card.priority !== "none" ? (
          <div>
            <dt>Priority</dt>
            <dd data-priority={card.priority}>{card.priority}</dd>
          </div>
        ) : null}
        {card.labels.length > 0 ? (
          <div>
            <dt>Labels</dt>
            <dd>{card.labels.join(", ")}</dd>
          </div>
        ) : null}
        {card.external.length > 0 ? (
          <div>
            <dt>GitHub</dt>
            <dd>{card.external.map((link) => link.reference).join(", ")}</dd>
          </div>
        ) : null}
      </dl>
      <Threads project={project} card={card} onOpenThread={onOpenThread} />
      <section className="issue-detail-description" aria-label="Description">
        {data === undefined ? (
          <p className="issue-detail-quiet">Reading…</p>
        ) : data.description.length > 0 ? (
          <>
            <ReplyMarkdown>{data.description}</ReplyMarkdown>
            {data.descriptionCut ? (
              <p className="issue-detail-quiet">
                Cut here. GitHub has the whole description.
              </p>
            ) : null}
          </>
        ) : (
          <p className="issue-detail-quiet">No description.</p>
        )}
      </section>
      <section className="issue-timeline" aria-label="Activity">
        {more && variant === "page" ? (
          <Button
            variant="ghost"
            size="sm"
            disabled={reading}
            onClick={() => void showEarlier()}
          >
            Show earlier
          </Button>
        ) : null}
        {shown.map((entry) => (
          <TimelineEntry
            key={entry.entryId}
            project={project}
            issueId={issueId}
            entry={entry}
          />
        ))}
      </section>
      <CommentBox project={project} issueId={issueId} />
    </article>
  )
}

function Threads({
  project,
  card,
  onOpenThread,
}: {
  project: string
  card: IssueCard
  onOpenThread: (threadId: string) => void
}) {
  const gatewayId = parseQualifiedId(project).gatewayId
  const threads = [
    ...(card.lead ? [{ ...card.lead, role: "Lead" }] : []),
    ...card.helpers.map((helper) => ({ ...helper, role: "Helping" })),
  ]
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  if (threads.length === 0) return null
  return (
    <section className="issue-threads" aria-label="Threads">
      {threads.map((thread) => {
        const id = qualifyEntityId(gatewayId, thread.threadId)
        const session = Object.hasOwn(sessions, id) ? sessions[id] : undefined
        return (
          <button
            key={thread.threadId}
            type="button"
            className="issue-thread"
            onClick={() => onOpenThread(id)}
          >
            <RandomAvatar
              className="issue-avatar"
              seed={id}
              name={session?.title ?? "Thread"}
            />
            <span className="issue-lead-name">{session?.title ?? "Thread"}</span>
            <span className="issue-thread-role">{thread.role}</span>
            {session?.status === "running" ? (
              <span className="issue-lead-state">working</span>
            ) : session?.status === "needs-you" ? (
              <span className="issue-lead-state">waiting on you</span>
            ) : null}
          </button>
        )
      })}
    </section>
  )
}

const changeWords: Record<string, string> = {
  opened: "opened this",
  statusChanged: "moved this",
  priorityChanged: "set the priority",
  titleChanged: "renamed this",
  descriptionChanged: "edited the description",
  labelsChanged: "changed the labels",
  parentChanged: "moved this under another issue",
  handedTo: "handed this to a thread",
  leadRemoved: "took the lead back",
  helperAdded: "added a helper",
  helperRemoved: "removed a helper",
  linked: "linked",
  unlinked: "unlinked",
  subIssueOpened: "opened a sub-issue",
}

function actorName(
  project: string,
  entry: IssueEntry,
  sessions: Record<string, { title: string }>,
) {
  if (entry.author.kind === "person") return "You"
  if (entry.author.kind === "tracker") return "GitHub"
  const id = qualifyEntityId(parseQualifiedId(project).gatewayId, entry.author.id)
  return (Object.hasOwn(sessions, id) ? sessions[id]?.title : undefined) ?? "A thread"
}

function TimelineEntry({
  project,
  issueId,
  entry,
}: {
  project: string
  issueId: string
  entry: IssueEntry
}) {
  const sessions = useWorkspaceSelector((state) => state.workspace.sessions)
  const who = actorName(project, entry, sessions)
  const when = dayFormat.format(entry.at)
  if (entry.kind === "event" && entry.event) {
    const event = entry.event as {
      change: string
      from?: string
      to?: string
      reference?: string
    }
    const fromTo =
      event.change === "statusChanged" && event.from && event.to
        ? ` from ${statusLabels[event.from as IssueStatusId] ?? event.from} to ${statusLabels[event.to as IssueStatusId] ?? event.to}`
        : event.reference
          ? ` ${event.reference}`
          : ""
    return (
      <Message className="issue-event" data-change={event.change}>
        <MessageContent>
          <p className="issue-event-line">
            <strong>{who}</strong> {changeWords[event.change] ?? event.change}
            {fromTo}
            <span className="issue-entry-time"> · {when}</span>
          </p>
        </MessageContent>
      </Message>
    )
  }
  return (
    <Message className="issue-comment">
      <MessageAvatar>
        <RandomAvatar
          className="issue-avatar"
          seed={`${entry.author.kind}:${entry.author.id}`}
          name={who}
        />
      </MessageAvatar>
      <MessageContent className="max-w-none">
        <MessageHeader>
          <strong>{who}</strong>
          {entry.intent && entry.intent !== "note" ? (
            <span className="issue-entry-intent">{entry.intent}</span>
          ) : null}
          <span className="issue-entry-time">{when}</span>
        </MessageHeader>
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
      </MessageContent>
    </Message>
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
          variant="link"
          size="sm"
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
        <Button type="submit" size="sm" disabled={sending || text.trim().length === 0}>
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
