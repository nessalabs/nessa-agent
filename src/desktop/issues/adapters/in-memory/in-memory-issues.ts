import { Refusal, following, issueBounds } from "@nessa/client/internal"
import type {
  Issue,
  IssueCard,
  IssueEntry,
  IssuesFollowed,
  IssuesGetGithubResult,
  IssueSourceResult,
  FollowHeard,
  FollowLink,
  LinkHeard,
} from "@nessa/client/internal"
import type { IssuesGateway, StartLead } from "../../application/ports"
import { gatewayText, utf8Bytes } from "../../model/issue-text"
import { isEveryProject } from "../../model/feed-key"
import { sampleGithubRead } from "./sample-github"

interface Stored {
  issue: Issue
  entries: IssueEntry[]
}

interface Live {
  readonly projectId: string
  readonly every: boolean
  readonly closedSince: number
  readonly heard: FollowHeard<IssuesFollowed, Error>
  place?: Place
  told?: string
}

interface Place {
  readonly history: string
  readonly seq: number
}

export interface InMemoryIssuesOptions {
  readonly latencyMs?: number
  readonly after?: (ms: number, run: () => void) => void
  readonly pause?: (ms: number, run: () => void) => () => void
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

const refused = (code: string, message: string, method = "issue") =>
  new Refusal(method, code, "no", { message, listed: true })

const notYours = () => refused("not_allowed", "not yours", "follow")

const textBytes = (text: string) => new TextEncoder().encode(text).length

const repositories = [
  { id: 101, fullName: "nessalabs/desktop-app", private: false, archived: false },
  { id: 102, fullName: "nessalabs/gateway", private: true, archived: false },
]

export function inMemoryIssues(settings: InMemoryIssuesOptions = {}): InMemoryIssues {
  const latency = settings.latencyMs ?? 0
  const later =
    settings.after ??
    ((ms: number, run: () => void) => {
      if (ms === 0) queueMicrotask(run)
      else setTimeout(run, ms)
    })
  const now = settings.now ?? (() => 1_700_000_000_000)
  let incarnation = 1
  let seq = 0
  let numbers = 0
  let entries = 0
  let held: { run(): void; lose(): void }[] | undefined
  const store = new Map<string, Stored>()
  const live = new Set<Live>()
  const watching = new Set<LinkHeard<Error>>()
  const githubMarks = new Map<string, { projectId: string; mark: number }>()
  const revoked = new Set<string>()
  const calls: string[] = []
  let started = 0
  const startedThread = (start: StartLead | undefined) => {
    started += 1
    return `started-${start?.agent ?? "default"}-${started}`
  }
  const githubHeld = new Map<string, IssuesGetGithubResult>()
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
        sourceRevision: held.version,
      },
    }
  }

  const deliver = (run: () => void, lose: () => void = () => undefined) => {
    const go = () => later(latency, run)
    if (held) held.push({ run: go, lose })
    else go()
  }
  const answer = <T>(make: () => T): Promise<T> =>
    new Promise((resolve, reject) =>
      deliver(
        () => {
          try {
            resolve(make())
          } catch (error) {
            reject(error)
          }
        },
        () => reject(new Error("The connection was lost")),
      ),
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
      lastEntryAtMs: stored.entries.at(-1)?.atMs ?? 0,
    } as IssueCard
  }

  function full(stored: Stored): Issue {
    return {
      ...stored.issue,
      ...tally(stored.issue.issueId),
      entryCount: stored.entries.length,
      lastEntryAtMs: stored.entries.at(-1)?.atMs ?? 0,
    } as Issue
  }

  function find(issue: string): Stored {
    const byId = store.get(issue)
    if (byId) return byId
    for (const stored of store.values())
      if (String(stored.issue.number) === issue) return stored
    throw refused("issue_not_found", "no such issue")
  }

  function check(projectId: string) {
    if (revoked.has(projectId)) throw refused("not_allowed", "not yours")
  }

  const seen = new Map<string, { readonly parentId?: string; readonly done: boolean }>()

  function moveParent(parentId: string | undefined) {
    const parent = parentId ? store.get(parentId) : undefined
    if (!parent) return
    seq += 1
    parent.issue = { ...parent.issue, changeSeq: seq }
  }

  function stamp(stored: Stored, entry?: Omit<IssueEntry, "entryId" | "atMs">) {
    seq += 1
    stored.issue = { ...stored.issue, changeSeq: seq, updatedAtMs: now() }
    if (entry)
      stored.entries.push({
        ...entry,
        entryId: `e${++entries}`,
        atMs: now(),
      } as IssueEntry)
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
    for (const sub of live)
      if (sub.every || sub.projectId === projectId) deliver(() => send(sub))
  }

  const follows = (sub: Live, projectId: string) =>
    sub.every ? !revoked.has(projectId) : projectId === sub.projectId

  const history = (sub: Live) =>
    [incarnation, ...(sub.every ? [...revoked].sort() : [])].join(" ")

  const closed = (issue: Issue) => issue.status === "done" || issue.status === "canceled"

  function factsOf(sub: Live): IssuesFollowed[] {
    if (!sub.every) {
      const reads = [...githubMarks]
        .filter(([, { projectId }]) => projectId === sub.projectId)
        .map(([issueId, { mark }]) => ({ issueId, mark }))
      return [{ source: sourceResult(sub.projectId) }, { github: { reads } }]
    }
    const open = new Map<string, number>()
    for (const { issue } of store.values()) {
      if (!follows(sub, issue.projectId)) continue
      open.set(
        issue.projectId,
        (open.get(issue.projectId) ?? 0) + (closed(issue) ? 0 : 1),
      )
    }
    const projects = [...open]
      .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
      .map(([projectId, count]) => ({ projectId, open: count }))
    return [{ counts: { projects } }]
  }

  function send(sub: Live, first = false) {
    if (!live.has(sub)) return
    const now = history(sub)
    const whole = sub.place?.history !== now || sub.place.seq > seq
    const from = whole ? 0 : (sub.place?.seq ?? 0)
    const changes: IssuesFollowed[] = [...store.values()]
      .filter(({ issue }) => follows(sub, issue.projectId) && issue.changeSeq > from)
      .filter(
        ({ issue }) => !whole || !closed(issue) || issue.updatedAtMs >= sub.closedSince,
      )
      .sort((a, b) => a.issue.changeSeq - b.issue.changeSeq)
      .map((stored) => ({ issue: card(stored) }))
    sub.place = { history: now, seq }
    const place = JSON.stringify(sub.place)
    const facts = factsOf(sub)
    const told = JSON.stringify(facts)
    if (whole || told !== sub.told) changes.push(...facts)
    sub.told = told
    if (changes.length === 0) {
      if (first || whole) sub.heard.part({ place, whole, more: false })
      return
    }
    changes.forEach((change, at) =>
      sub.heard.part({
        change,
        ...(at === changes.length - 1 ? { place } : {}),
        whole: whole && at === 0,
        more: at < changes.length - 1,
      }),
    )
  }

  function lose() {
    live.clear()
    const waiting = held ?? []
    held = undefined
    for (const each of waiting) each.lose()
    for (const heard of watching) heard.connected(false)
    deliver(() => {
      for (const heard of watching) heard.connected(true)
    })
  }

  function write(
    issue: string,
    version: number,
    change: (stored: Stored) => void,
  ): Issue {
    const stored = find(issue)
    check(stored.issue.projectId)
    if (stored.issue.revision !== version) throw refused("revision_moved", "stale")
    change(stored)
    stored.issue = { ...stored.issue, revision: stored.issue.revision + 1 }
    return full(stored)
  }

  function text(value: string, max: number): string {
    if (value.length === 0 || value !== gatewayText(value) || utf8Bytes(value) > max)
      throw refused("invalid_request", "text the gateway does not take")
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
          createdAtMs: now(),
          revision: 1,
          helpers: [],
          childCount: 0,
          ...fields,
          issueId,
          changeSeq: 0,
          updatedAtMs: now(),
        } as Issue,
        entries: [],
      }
      store.set(issueId, stored)
      stamp(stored, {
        author: stored.issue.createdBy,
        kind: "event",
        event: { change: "opened" },
      } as Omit<IssueEntry, "entryId" | "atMs">)
      return full(stored)
    },

    touch(issueId, change) {
      const stored = find(issueId)
      const { comment, question, ...fields } = change
      stored.issue = { ...stored.issue, ...fields }
      if (Object.keys(fields).length > 0)
        stored.issue = { ...stored.issue, revision: stored.issue.revision + 1 }
      const threadId = stored.issue.lead?.sessionId ?? "thread"
      stamp(
        stored,
        question !== undefined
          ? ({
              author: { kind: "session", id: threadId },
              kind: "comment",
              body: question.body,
              intent: "question",
              decision: { sessionId: threadId, decisionId: question.decisionId },
            } as Omit<IssueEntry, "entryId" | "atMs">)
          : comment === undefined
            ? undefined
            : ({
                author: { kind: "session", id: threadId },
                kind: "comment",
                body: comment,
              } as Omit<IssueEntry, "entryId" | "atMs">),
      )
      return full(stored)
    },

    elsewhere() {
      seq += 1
    },

    drop: lose,

    lag(projectId) {
      for (const sub of live) {
        if (sub.projectId !== projectId) continue
        live.delete(sub)
        sub.heard.ended({ again: true })
      }
    },

    restore(keep = () => true) {
      incarnation += 1
      seq = 0
      for (const [id, stored] of store) {
        if (!keep(stored.issue)) store.delete(id)
        else {
          seq += 1
          stored.issue = { ...stored.issue, changeSeq: seq, revision: 1 }
        }
      }
      lose()
    },

    grant(projectId) {
      revoked.delete(projectId)
      wake(projectId)
    },

    revoke(projectId) {
      revoked.add(projectId)
      for (const sub of live) {
        if (sub.projectId !== projectId) continue
        live.delete(sub)
        const refusal = notYours()
        sub.heard.ended({ again: false, refusal })
      }
      wake(projectId)
    },

    hold() {
      held ??= []
    },

    release() {
      const waiting = held ?? []
      held = undefined
      for (const each of waiting) each.run()
    },

    follow(projectId, { closedSince, ...options }) {
      if (!Number.isSafeInteger(closedSince))
        throw refused("invalid_request", "closedSince is whole milliseconds")
      const opened = new Map<number, Live>()
      const every = isEveryProject(projectId)
      const link: FollowLink<IssuesFollowed, Error> = {
        watch(heard) {
          watching.add(heard)
          heard.connected(true)
          return () => watching.delete(heard)
        },
        open(open, after, heard) {
          calls.push("follow")
          const sub: Live = {
            projectId,
            every,
            closedSince,
            heard,
            ...(after === undefined ? {} : { place: JSON.parse(after) as Place }),
          }
          opened.set(open, sub)
          live.add(sub)
          deliver(() => {
            if (!live.has(sub)) return
            if (every || !revoked.has(projectId)) return send(sub, true)
            live.delete(sub)
            const refusal = notYours()
            heard.ended({ again: false, refusal })
          })
        },
        stop(open) {
          const sub = opened.get(open)
          if (sub) live.delete(sub)
        },
      }
      const pause = (ms: number, run: () => void) => {
        const timer = setTimeout(run, ms)
        return () => clearTimeout(timer)
      }
      return following(link, { after: settings.pause ?? pause, chance: () => 1 }, options)
    },

    children(parent, cursor = 0) {
      calls.push("children")
      return answer(() => {
        const project = store.get(parent)?.issue.projectId
        if (project === undefined || revoked.has(project))
          throw refused("issue_not_found", "no such issue")
        const all = [...store.values()]
          .filter(({ issue }) => issue.parentId === parent && issue.number > cursor)
          .sort((a, b) => a.issue.number - b.issue.number)
        const issues = all.slice(0, 256).map(card)
        const last = issues.at(-1)
        return all.length <= 256 || !last
          ? { items: issues, complete: true }
          : { items: issues, complete: false, next: { number: last.number } }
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

    readText({ issueId: issue, entryId }) {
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
          ...(params.parentIssueId ? { parentId: params.parentIssueId } : {}),
          ...(params.leadSessionId || params.startLead
            ? {
                status: "working",
                lead: {
                  sessionId: params.leadSessionId ?? startedThread(params.startLead),
                  startedAtMs: now(),
                },
              }
            : {}),
        })
      })
    },

    setStatus({ issueId: issue, ifRevision: version, action }) {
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
          if (!legal) throw refused("issue_status_move", "no such move")
          stored.issue = { ...stored.issue, status: to }
          if (to === "done" || to === "canceled") {
            const { lead: _lead, ...rest } = stored.issue
            stored.issue = { ...rest, helpers: [] } as Issue
          }
          stamp(stored, {
            author: { kind: "person", id: "owner" },
            kind: "event",
            event: { change: "statusChanged", from, to },
          } as Omit<IssueEntry, "entryId" | "atMs">)
        }),
      )
    },

    handOff({ issueId: issue, ifRevision: version, sessionId: named, startLead }) {
      const threadId = startLead ? startedThread(startLead) : (named ?? null)
      calls.push(`handOff:${startLead ? "new" : (threadId ?? "back")}`)
      return answer(() =>
        write(issue, version, (stored) => {
          if (threadId === null) {
            if (!stored.issue.lead) throw refused("not_linked", "no lead")
            const { lead: _lead, ...rest } = stored.issue
            stored.issue = { ...rest, status: "todo" } as Issue
          } else {
            stored.issue = {
              ...stored.issue,
              status: "working",
              lead: { sessionId: threadId, startedAtMs: now() },
            }
          }
          stamp(stored, {
            author: { kind: "person", id: "owner" },
            kind: "event",
            event: {
              change: threadId ? "handedTo" : "leadRemoved",
              sessionId: threadId ?? undefined,
            },
          } as Omit<IssueEntry, "entryId" | "atMs">)
        }),
      )
    },

    comment({ issueId: issue, body }) {
      calls.push("comment")
      return answer(() => {
        const stored = find(issue)
        check(stored.issue.projectId)
        stamp(stored, {
          author: { kind: "person", id: "owner" },
          kind: "comment",
          body: text(body, issueBounds.textBytes),
        } as Omit<IssueEntry, "entryId" | "atMs">)
        const entry = stored.entries.at(-1)
        if (!entry) throw new Error("the comment was not kept")
        return { entryId: entry.entryId, issueId: stored.issue.issueId, atMs: entry.atMs }
      })
    },

    setSource({ project: projectId, source, ifSourceRevision: sourceVersion }) {
      calls.push(`setSource:${source.kind}`)
      return answer(() => {
        const held = sourceOf(projectId)
        if (sourceVersion !== undefined && sourceVersion !== held.version)
          throw refused("revision_moved", "the source changed")
        if (source.kind === "provider")
          throw refused("not_allowed", "no configured provider")
        if (
          source.kind === "github" &&
          !repositories.some((r) => r.fullName === source.repository)
        )
          throw refused("issue_source_not_found", "no such repository")
        sources.set(projectId, {
          kind: source.kind,
          ...(source.kind === "github" && source.repository
            ? { repository: source.repository }
            : {}),
          version: held.version + 1,
        })
        const result = sourceResult(projectId)
        wake(projectId)
        return result
      })
    },

    repositories() {
      calls.push("repositories")
      return answer(() => ({
        items: [...repositories],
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
        if (githubRefusal) throw refused(githubRefusal, "refused")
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
      const { issueId: id, projectId } = stored.issue
      const mark = (githubMarks.get(id)?.mark ?? 0) + 1
      githubMarks.set(id, { projectId, mark })
      wake(projectId)
    },

    githubRefuse(code) {
      githubRefusal = code
    },
  }
  return gateway
}
