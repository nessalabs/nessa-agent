/**
 * An issue store and its feed, in memory, behaving as the gateway's does
 * (`contract-core` and `issues-view.md`): one change counter per owner that
 * every write takes a new number from, an incarnation that a restore
 * rotates, snapshot pages bound to a subscription and read as the store
 * stands, and `issue.changed` frames past each subscription's cursor. A test
 * or the seeded window drives it: `drop` loses the connection, `lag` ends a
 * feed `lagging`, `restore` recreates the store, `revoke` refuses every feed,
 * and `hold` keeps answers until `release`.
 *
 * It is a test double and the seeded window's gateway; the real one is
 * `adapters/gateway/issue-gateway.ts`.
 */
import { NessaRpcError, issueBounds } from "@nessa/client"
import type {
  Issue,
  IssueCard,
  IssueChangesFrame,
  IssueCursor,
  IssueEntry,
  IssueSourceResult,
} from "@nessa/client"
import type { IssueFeed, IssueFeedEvents, IssuesGateway } from "../../application/ports"
import { gatewayText, utf8Bytes } from "../../model/issue-text"

interface Stored {
  issue: Issue
  entries: IssueEntry[]
}

interface Live {
  id: string
  projectId: string
  cursor: number
  events: IssueFeedEvents
  incarnation: string
  closed: boolean
}

export interface InMemoryIssuesOptions {
  /** Every answer and frame waits this many milliseconds, so races can be seen. */
  readonly latencyMs?: number
  readonly after?: (ms: number, run: () => void) => void
  readonly now?: () => number
}

export interface InMemoryIssues extends IssuesGateway {
  /** Open an issue as someone else would; answers it as stored. */
  seed(issue: Partial<Issue> & { projectId: string; title: string }): Issue
  /** Change an issue as someone else would (an agent, another window). */
  touch(issueId: string, change: Partial<Issue> & { comment?: string }): Issue
  /** Another project of the same owner changes: the counter moves on. */
  elsewhere(): void
  /** The connection goes: every feed ends `disconnected`. */
  drop(): void
  /** One project's feed ends `lagging`. */
  lag(projectId: string): void
  /** The store is recreated: a new incarnation, numbers start again. */
  restore(keep?: (issue: Issue) => boolean): void
  /** The caller loses the project: its feeds end refused. */
  revoke(projectId: string): void
  /** Keep every answer until `release`. */
  hold(): void
  release(): void
  readonly calls: readonly string[]
  issues(projectId: string): readonly Issue[]
}

const textBytes = (text: string) => new TextEncoder().encode(text).length

/** The repositories the in-memory GitHub app reaches. */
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
  // Each project's source and its version, which moves on with every change.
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

  function card(stored: Stored): IssueCard {
    const {
      description,
      descriptionCut: _c,
      descriptionSourceBytes: _s,
      ...fields
    } = stored.issue
    return {
      ...fields,
      descriptionBytes: textBytes(description),
      helperCount: fields.helpers.length,
      entryCount: stored.entries.length,
      lastEntryAt: stored.entries.at(-1)?.at ?? 0,
    } as IssueCard
  }

  function full(stored: Stored): Issue {
    return {
      ...stored.issue,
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

  /** Every write takes the next number, then the project's feeds are woken. */
  function stamp(stored: Stored, entry?: Omit<IssueEntry, "entryId" | "at">) {
    seq += 1
    stored.issue = { ...stored.issue, changeSeq: seq, updatedAt: now() }
    if (entry)
      stored.entries.push({ ...entry, entryId: `e${++entries}`, at: now() } as IssueEntry)
    wake(stored.issue.projectId)
  }

  function wake(projectId: string) {
    for (const sub of live.values()) {
      if (sub.projectId !== projectId || sub.closed) continue
      deliver(() => send(sub))
    }
  }

  function send(sub: Live) {
    if (sub.closed || sub.incarnation !== inc()) return
    const past = [...store.values()]
      .filter(
        (s) => s.issue.projectId === sub.projectId && s.issue.changeSeq > sub.cursor,
      )
      .sort((a, b) => a.issue.changeSeq - b.issue.changeSeq)
      .slice(0, 64)
    const last = past.at(-1)
    if (!last) return
    const frame: IssueChangesFrame = {
      after: { incarnation: sub.incarnation, changeSeq: sub.cursor },
      cursor: { incarnation: sub.incarnation, changeSeq: last.issue.changeSeq },
      issues: past.map(card),
    }
    sub.cursor = frame.cursor.changeSeq
    sub.events.changes(frame)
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

  /** The gateway's text rule (`bounded`): trimmed, within its bytes, no control character but \n and \t. */
  function text(value: string, max: number): string {
    if (value.length === 0 || value !== gatewayText(value) || utf8Bytes(value) > max)
      throw new NessaRpcError("invalid_request", "text the gateway does not take")
    return value
  }

  const gateway: InMemoryIssues = {
    bounds: issueBounds,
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
      const { comment, ...fields } = change
      stored.issue = { ...stored.issue, ...fields }
      if (Object.keys(fields).length > 0)
        stored.issue = { ...stored.issue, version: stored.issue.version + 1 }
      stamp(
        stored,
        comment === undefined
          ? undefined
          : ({
              author: { kind: "thread", id: stored.issue.lead?.threadId ?? "thread" },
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

    revoke(projectId) {
      revoked.add(projectId)
      for (const sub of [...live.values()])
        if (sub.projectId === projectId)
          end(sub, { reason: "refused", code: "issue_not_permitted" })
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
        check(projectId)
        const resumed =
          after !== undefined && after.incarnation === inc() && after.changeSeq <= seq
        const sub: Live = {
          id: String(++subscriptions),
          projectId,
          cursor: resumed ? after.changeSeq : seq,
          events,
          incarnation: inc(),
          closed: false,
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

    page(subscriptionId, { cursor, closedSince }) {
      calls.push("page")
      return answer(() => {
        const sub = live.get(subscriptionId)
        if (!sub) throw new NessaRpcError("unknown_subscription", "ended")
        check(sub.projectId)
        // The schema's integer, as the gateway checks it.
        if (closedSince !== undefined && !Number.isSafeInteger(closedSince))
          throw new NessaRpcError("invalid_request", "closedSince is whole milliseconds")
        const from = cursor?.number ?? 0
        const all = [...store.values()]
          .filter(
            (s) =>
              s.issue.projectId === sub.projectId &&
              s.issue.number > from &&
              (closedSince === undefined ||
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
          ...(params.leadThreadId
            ? {
                status: "working",
                lead: { threadId: params.leadThreadId, startedAt: now() },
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

    handOff({ issue, version, threadId }) {
      calls.push(`handOff:${threadId ?? "back"}`)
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
  }
  return gateway
}
