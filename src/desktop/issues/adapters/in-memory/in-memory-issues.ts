import { NessaRpcError, issueBounds } from "@nessa/client/internal"
import type {
  Issue,
  IssueCard,
  IssueChangesFrame,
  IssueCursor,
  IssueEntry,
  IssueReadGithubResult,
  IssueSourceResult,
} from "@nessa/client/internal"
import type {
  IssueFeed,
  IssueFeedEvents,
  IssuesGateway,
  StartLead,
} from "../../application/ports"
import { gatewayText, utf8Bytes } from "../../model/issue-text"
import { isEveryProject } from "../../model/feed-key"
import { sampleGithubRead } from "./sample-github"

interface Stored {
  issue: Issue
  entries: IssueEntry[]
}

interface Live {
  id: string
  projectId: string
  every: boolean
  cursor: number
  events: IssueFeedEvents
  incarnation: string
  closed: boolean
  told?: string
  hidden: Set<string>
}

export interface InMemoryIssuesOptions {
  readonly latencyMs?: number
  readonly after?: (ms: number, run: () => void) => void
  readonly now?: () => number
}

export interface InMemoryIssues extends IssuesGateway {
  seed(issue: Partial<Issue> & { projectId: string; title: string }): Issue
  touch(
    issueId: string,
    change: Partial<Issue> & {
      comment?: string
      question?: { readonly body: string; readonly decisionId: string }
    },
  ): Issue
  elsewhere(): void
  drop(): void
  lag(projectId: string): void
  restore(keep?: (issue: Issue) => boolean): void
  revoke(projectId: string): void
  grant(projectId: string): void
  githubRead(issueId: string): void
  githubRefuse(code: string | null): void
  hold(): void
  release(): void
  readonly calls: readonly string[]
  issues(projectId: string): readonly Issue[]
}

const textBytes = (text: string) => new TextEncoder().encode(text).length

const repositories = [
  { id: 101, fullName: "nessalabs/desktop-app", private: false, archived: false },
  { id: 102, fullName: "nessalabs/gateway", private: true, archived: false },
]

export function inMemoryIssues(options: InMemoryIssuesOptions = {}): InMemoryIssues {
  const latency = options.latencyMs ?? 0
  const later =
    options.after ??
    ((ms: number, run: () => void) => {
      if (ms === 0) queueMicrotask(run)
      else setTimeout(run, ms)
    })
  const now = options.now ?? (() => 1_700_000_000_000)
  let incarnation = 1
  let seq = 0
  let numbers = 0
  let subscriptions = 0
  let entries = 0
  let held: (() => void)[] | undefined
  const store = new Map<string, Stored>()
  const live = new Map<string, Live>()
  const revoked = new Set<string>()
  const calls: string[] = []
  let started = 0
  const startedThread = (start: StartLead | undefined) => {
    started += 1
    return `started-${start?.agent ?? "default"}-${started}`
  }
  const githubHeld = new Map<string, IssueReadGithubResult>()
  let githubRefusal: string | null = null
  const sources = new Map<
    string,
    { kind: "nessa" | "github"; repository?: string; version: number }
  >()
  const sourceOf = (projectId: string) =>
    sources.get(projectId) ?? { kind: "nessa" as const, version: 0 }
  const sourceResult = (projectId: string): IssueSourceResult => {
    const held = sourceOf(projectId)
    return {
      projectId,
      source: {
        kind: held.kind,
        ...(held.repository ? { repository: held.repository } : {}),
        state: "armed",
      },
      sync: {
        state: held.kind === "github" ? "idle" : "off",
        sourceVersion: held.version,
      },
    }
  }

  const inc = () => `inc-${incarnation}`
  const deliver = (run: () => void) => {
    const go = () => later(latency, run)
    if (held) held.push(go)
    else go()
  }
  const answer = <T>(make: () => T): Promise<T> =>
    new Promise((resolve, reject) =>
      deliver(() => {
        try {
          resolve(make())
        } catch (error) {
          reject(error)
        }
      }),
    )

  function tally(issueId: string) {
    let childCount = 0
    let doneChildren = 0
    for (const each of store.values()) {
      if (each.issue.parentId !== issueId) continue
      childCount++
      if (each.issue.status === "done") doneChildren++
    }
    return { childCount, doneChildren }
  }

  function card(stored: Stored): IssueCard {
    const {
      description,
      descriptionCut: _c,
      descriptionSourceBytes: _s,
      ...fields
    } = stored.issue
    return {
      ...fields,
      ...tally(stored.issue.issueId),
      descriptionBytes: textBytes(description),
      helperCount: fields.helpers.length,
      entryCount: stored.entries.length,
      lastEntryAt: stored.entries.at(-1)?.at ?? 0,
    } as IssueCard
  }

  function full(stored: Stored): Issue {
    return {
      ...stored.issue,
      ...tally(stored.issue.issueId),
      entryCount: stored.entries.length,
      lastEntryAt: stored.entries.at(-1)?.at ?? 0,
    } as Issue
  }

  function find(issue: string): Stored {
    const byId = store.get(issue)
    if (byId) return byId
    for (const stored of store.values())
      if (String(stored.issue.number) === issue) return stored
    throw new NessaRpcError("issue_not_found", "no such issue")
  }

  function check(projectId: string) {
    if (revoked.has(projectId))
      throw new NessaRpcError("issue_not_permitted", "not yours")
  }

  const seen = new Map<string, { readonly parentId?: string; readonly done: boolean }>()

  function moveParent(parentId: string | undefined) {
    const parent = parentId ? store.get(parentId) : undefined
    if (!parent) return
    seq += 1
    parent.issue = { ...parent.issue, changeSeq: seq }
  }

  function stamp(stored: Stored, entry?: Omit<IssueEntry, "entryId" | "at">) {
    seq += 1
    stored.issue = { ...stored.issue, changeSeq: seq, updatedAt: now() }
    if (entry)
      stored.entries.push({ ...entry, entryId: `e${++entries}`, at: now() } as IssueEntry)
    const after = {
      parentId: stored.issue.parentId,
      done: stored.issue.status === "done",
    }
    const before = seen.get(stored.issue.issueId)
    seen.set(stored.issue.issueId, after)
    if (before === undefined) moveParent(after.parentId)
    else if (before.parentId !== after.parentId) {
      moveParent(before.parentId)
      moveParent(after.parentId)
    } else if (before.done !== after.done) moveParent(after.parentId)
    wake(stored.issue.projectId)
  }

  function wake(projectId: string) {
    for (const sub of live.values()) {
      if ((!sub.every && sub.projectId !== projectId) || sub.closed) continue
      deliver(() => send(sub))
    }
  }

  const follows = (sub: Live, projectId: string) =>
    sub.every ? !revoked.has(projectId) : projectId === sub.projectId

  function send(sub: Live) {
    if (sub.closed || sub.incarnation !== inc()) return
    for (const s of store.values())
      if (s.issue.changeSeq > sub.cursor && !follows(sub, s.issue.projectId))
        sub.hidden.add(s.issue.projectId)
    const past = [...store.values()]
      .filter((s) => follows(sub, s.issue.projectId) && s.issue.changeSeq > sub.cursor)
      .sort((a, b) => a.issue.changeSeq - b.issue.changeSeq)
      .slice(0, 64)
    const last = past.at(-1)
    if (last) {
      const frame: IssueChangesFrame = {
        after: { incarnation: sub.incarnation, changeSeq: sub.cursor },
        cursor: { incarnation: sub.incarnation, changeSeq: last.issue.changeSeq },
        issues: past.map(card),
      }
      sub.cursor = frame.cursor.changeSeq
      sub.events.changes(frame)
    }
    if (sub.every) sendCounts(sub)
  }

  function sendCounts(sub: Live) {
    const open = new Map<string, number>()
    for (const { issue } of store.values()) {
      if (!follows(sub, issue.projectId)) continue
      const closed = issue.status === "done" || issue.status === "canceled"
      open.set(issue.projectId, (open.get(issue.projectId) ?? 0) + (closed ? 0 : 1))
    }
    const projects = [...open]
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .map(([projectId, count]) => ({ projectId, open: count }))
    const told = JSON.stringify(projects)
    if (sub.told === told) return
    sub.told = told
    sub.events.counts?.({ projects })
  }

  function end(sub: Live, end: Parameters<IssueFeedEvents["ended"]>[0]) {
    if (sub.closed) return
    sub.closed = true
    live.delete(sub.id)
    sub.events.ended(end)
  }

  function write(
    issue: string,
    version: number,
    change: (stored: Stored) => void,
  ): Issue {
    const stored = find(issue)
    check(stored.issue.projectId)
    if (stored.issue.version !== version) throw new NessaRpcError("issue_stale", "stale")
    change(stored)
    stored.issue = { ...stored.issue, version: stored.issue.version + 1 }
    return full(stored)
  }

  function text(value: string, max: number): string {
    if (value.length === 0 || value !== gatewayText(value) || utf8Bytes(value) > max)
      throw new NessaRpcError("invalid_request", "text the gateway does not take")
    return value
  }

  const gateway: InMemoryIssues = {
    bounds: issueBounds,
    projectOf: (projectId) => projectId,
    get calls() {
      return calls
    },
    issues: (projectId) =>
      [...store.values()].filter((s) => s.issue.projectId === projectId).map(full),

    seed(fields) {
      numbers += 1
      const issueId = fields.issueId ?? `iss_${numbers}`
      const stored: Stored = {
        issue: {
          number: numbers,
          description: "",
          status: "todo",
          priority: "none",
          labels: [],
          external: [],
          createdBy: { kind: "person", id: "owner" },
          createdAt: now(),
          version: 1,
          helpers: [],
          childCount: 0,
          ...fields,
          issueId,
          changeSeq: 0,
          updatedAt: now(),
        } as Issue,
        entries: [],
      }
      store.set(issueId, stored)
      stamp(stored, {
        author: stored.issue.createdBy,
        kind: "event",
        event: { change: "opened" },
      } as Omit<IssueEntry, "entryId" | "at">)
      return full(stored)
    },

    touch(issueId, change) {
      const stored = find(issueId)
      const { comment, question, ...fields } = change
      stored.issue = { ...stored.issue, ...fields }
      if (Object.keys(fields).length > 0)
        stored.issue = { ...stored.issue, version: stored.issue.version + 1 }
      const threadId = stored.issue.lead?.threadId ?? "thread"
      stamp(
        stored,
        question !== undefined
          ? ({
              author: { kind: "thread", id: threadId },
              kind: "comment",
              body: question.body,
              intent: "question",
              decision: { threadId, decisionId: question.decisionId },
            } as Omit<IssueEntry, "entryId" | "at">)
          : comment === undefined
            ? undefined
            : ({
                author: { kind: "thread", id: threadId },
                kind: "comment",
                body: comment,
              } as Omit<IssueEntry, "entryId" | "at">),
      )
      return full(stored)
    },

    elsewhere() {
      seq += 1
    },

    drop() {
      for (const sub of [...live.values()]) end(sub, { reason: "disconnected" })
      held = undefined
    },

    lag(projectId) {
      for (const sub of [...live.values()])
        if (sub.projectId === projectId) end(sub, { reason: "lagging" })
    },

    restore(keep = () => true) {
      incarnation += 1
      seq = 0
      for (const [id, stored] of [...store]) {
        if (!keep(stored.issue)) store.delete(id)
        else {
          seq += 1
          stored.issue = { ...stored.issue, changeSeq: seq, version: 1 }
        }
      }
      for (const sub of [...live.values()]) end(sub, { reason: "disconnected" })
    },

    grant(projectId) {
      revoked.delete(projectId)
      for (const sub of [...live.values()])
        if (sub.every && sub.hidden.has(projectId)) end(sub, { reason: "source_closed" })
    },

    revoke(projectId) {
      revoked.add(projectId)
      for (const sub of [...live.values()])
        if (sub.projectId === projectId)
          end(sub, { reason: "refused", code: "issue_not_permitted" })
      wake(projectId)
    },

    hold() {
      held ??= []
    },

    release() {
      const waiting = held ?? []
      held = undefined
      for (const go of waiting) go()
    },

    follow(projectId, events, { after }) {
      calls.push("subscribe")
      return answer((): IssueFeed => {
        const every = isEveryProject(projectId)
        if (!every) check(projectId)
        const resumed =
          !every &&
          after !== undefined &&
          after.incarnation === inc() &&
          after.changeSeq <= seq
        const sub: Live = {
          id: String(++subscriptions),
          projectId,
          every,
          cursor: resumed ? after.changeSeq : seq,
          events,
          incarnation: inc(),
          closed: false,
          hidden: new Set(revoked),
        }
        live.set(sub.id, sub)
        const head: IssueCursor = { incarnation: inc(), changeSeq: seq }
        deliver(() => send(sub))
        return {
          id: sub.id,
          head,
          resumed,
          close: async () => {
            sub.closed = true
            live.delete(sub.id)
          },
        }
      })
    },

    page(subscriptionId, { cursor, closedSince, parent }) {
      calls.push("page")
      return answer(() => {
        const sub = live.get(subscriptionId)
        if (!sub) throw new NessaRpcError("unknown_subscription", "ended")
        if (!sub.every) check(sub.projectId)
        if (closedSince !== undefined && !Number.isSafeInteger(closedSince))
          throw new NessaRpcError("invalid_request", "closedSince is whole milliseconds")
        if (parent !== undefined && closedSince !== undefined)
          throw new NessaRpcError("invalid_request", "parent is not with closedSince")
        const parentProject =
          parent === undefined ? undefined : store.get(parent)?.issue.projectId
        if (
          parent !== undefined &&
          (parentProject === undefined || !follows(sub, parentProject))
        )
          throw new NessaRpcError("issue_not_found", "no such issue")
        const from = cursor?.number ?? 0
        const all = [...store.values()]
          .filter(
            (s) =>
              follows(sub, s.issue.projectId) &&
              s.issue.number > from &&
              (parent === undefined || s.issue.parentId === parent) &&
              (parent !== undefined ||
                closedSince === undefined ||
                (s.issue.status !== "done" && s.issue.status !== "canceled") ||
                s.issue.updatedAt >= closedSince),
          )
          .sort((a, b) => a.issue.number - b.issue.number)
        const issues = all.slice(0, 256).map(card)
        const complete = all.length <= 256
        const last = issues.at(-1)
        return complete || !last
          ? { issues, complete: true }
          : { issues, complete, cursor: { number: last.number } }
      })
    },

    read(issue) {
      calls.push("read")
      return answer(() => {
        const stored = find(issue)
        check(stored.issue.projectId)
        return {
          issue: full(stored),
          entries: stored.entries.slice(-20),
          moreEntries: stored.entries.length > 20,
        }
      })
    },

    readText({ issue, entryId }) {
      return answer(() => {
        const stored = find(issue)
        const entry =
          entryId === undefined
            ? undefined
            : stored.entries.find((each) => each.entryId === entryId)
        const text = entry ? (entry.body ?? "") : stored.issue.description
        return { text, bytes: textBytes(text) }
      })
    },

    create(params) {
      calls.push("create")
      return answer(() => {
        check(params.project)
        return gateway.seed({
          projectId: params.project,
          title: text(params.title, issueBounds.titleBytes),
          description:
            params.description === undefined
              ? ""
              : text(params.description, issueBounds.textBytes),
          ...(params.parent ? { parentId: params.parent } : {}),
          ...(params.leadThreadId || params.startLead
            ? {
                status: "working",
                lead: {
                  threadId: params.leadThreadId ?? startedThread(params.startLead),
                  startedAt: now(),
                },
              }
            : {}),
        })
      })
    },

    setStatus({ issue, version, action }) {
      calls.push(`setStatus:${action}`)
      return answer(() =>
        write(issue, version, (stored) => {
          const from = stored.issue.status
          const to = (
            {
              close: "done",
              cancel: "canceled",
              reopen: "todo",
              park: "backlog",
              unpark: "todo",
            } as const
          )[action]
          const legal =
            (action === "park" && from === "todo") ||
            (action === "unpark" && from === "backlog") ||
            (action === "reopen" && (from === "done" || from === "canceled")) ||
            ((action === "close" || action === "cancel") &&
              from !== "done" &&
              from !== "canceled")
          if (!legal) throw new NessaRpcError("issue_status_move", "no such move")
          stored.issue = { ...stored.issue, status: to }
          if (to === "done" || to === "canceled") {
            const { lead: _lead, ...rest } = stored.issue
            stored.issue = { ...rest, helpers: [] } as Issue
          }
          stamp(stored, {
            author: { kind: "person", id: "owner" },
            kind: "event",
            event: { change: "statusChanged", from, to },
          } as Omit<IssueEntry, "entryId" | "at">)
        }),
      )
    },

    handOff({ issue, version, threadId: named, startLead }) {
      const threadId = startLead ? startedThread(startLead) : (named ?? null)
      calls.push(`handOff:${startLead ? "new" : (threadId ?? "back")}`)
      return answer(() =>
        write(issue, version, (stored) => {
          if (threadId === null) {
            if (!stored.issue.lead) throw new NessaRpcError("issue_not_there", "no lead")
            const { lead: _lead, ...rest } = stored.issue
            stored.issue = { ...rest, status: "todo" } as Issue
          } else {
            stored.issue = {
              ...stored.issue,
              status: "working",
              lead: { threadId, startedAt: now() },
            }
          }
          stamp(stored, {
            author: { kind: "person", id: "owner" },
            kind: "event",
            event: {
              change: threadId ? "handedTo" : "leadRemoved",
              threadId: threadId ?? undefined,
            },
          } as Omit<IssueEntry, "entryId" | "at">)
        }),
      )
    },

    comment({ issue, body }) {
      calls.push("comment")
      return answer(() => {
        const stored = find(issue)
        check(stored.issue.projectId)
        stamp(stored, {
          author: { kind: "person", id: "owner" },
          kind: "comment",
          body: text(body, issueBounds.textBytes),
        } as Omit<IssueEntry, "entryId" | "at">)
        const entry = stored.entries.at(-1)
        if (!entry) throw new Error("the comment was not kept")
        return { entryId: entry.entryId, issueId: stored.issue.issueId, at: entry.at }
      })
    },

    readSource(projectId) {
      calls.push("readSource")
      return answer(() => sourceResult(projectId))
    },

    setSource({ project: projectId, source, sourceVersion }) {
      calls.push(`setSource:${source.kind}`)
      return answer(() => {
        const held = sourceOf(projectId)
        if (sourceVersion !== undefined && sourceVersion !== held.version)
          throw new NessaRpcError("issue_source_stale", "the source changed")
        if (source.kind === "provider")
          throw new NessaRpcError("issue_not_permitted", "no configured provider")
        if (
          source.kind === "github" &&
          !repositories.some((r) => r.fullName === source.repository)
        )
          throw new NessaRpcError("issue_source_not_found", "no such repository")
        sources.set(projectId, {
          kind: source.kind,
          ...(source.kind === "github" && source.repository
            ? { repository: source.repository }
            : {}),
          version: held.version + 1,
        })
        const result = sourceResult(projectId)
        for (const sub of live.values()) {
          if (sub.projectId !== projectId || sub.closed) continue
          const { projectId: _p, ...frame } = result
          deliver(() => sub.events.sourceChanged?.({ projectId, ...frame }))
        }
        return result
      })
    },

    repositories() {
      calls.push("repositories")
      return answer(() => ({
        repositories: [...repositories],
        complete: true,
        installUrl: "https://github.com/apps/nessa/installations/new",
      }))
    },

    sync() {
      return answer(() => ({}))
    },

    readGithub(issue, refresh) {
      calls.push(`readGithub:${refresh}`)
      return answer(() => {
        if (githubRefusal) throw new NessaRpcError(githubRefusal, "refused")
        const stored = find(issue)
        check(stored.issue.projectId)
        const id = stored.issue.issueId
        const links = stored.issue.external.map((link) => link.reference)
        const held = githubHeld.get(id)
        if (held && refresh === "cached") return held
        const read = sampleGithubRead(id, links, now())
        githubHeld.set(id, read)
        return read
      })
    },

    githubRead(issueId) {
      const stored = find(issueId)
      githubHeld.delete(stored.issue.issueId)
      for (const sub of live.values()) {
        if (sub.projectId !== stored.issue.projectId || sub.closed) continue
        deliver(() => sub.events.githubChanged?.({ issueId: stored.issue.issueId }))
      }
    },

    githubRefuse(code) {
      githubRefusal = code
    },
  }
  return gateway
}
