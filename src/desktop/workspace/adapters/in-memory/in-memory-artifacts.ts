import { artifactBounds } from "@nessa/client/internal"
import type { ArtifactChanges, ArtifactSource } from "../../application/ports"
import {
  artifactKindOf,
  ArtifactRefused,
  type ArtifactAnchor,
  type ArtifactAuthor,
  type ArtifactChange,
  type ArtifactComment,
  type ArtifactKey,
  type ArtifactVersion,
  sameArtifact,
  threadEditsOf,
} from "../../model/artifacts"
import { firstLineOf } from "../../model/first-line"
import type { FilePart } from "../../model/transcript"
import type {
  LibraryKind,
  LibraryPage,
  LibraryReach,
  LibraryWireRow,
} from "../../model/artifact-library"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../model/gateway-id"
import { libraryKinds } from "../../model/artifact-library"

export interface SeededListing {
  readonly kind: LibraryKind
  readonly reach: LibraryReach
  readonly publisher: "person" | "agent"
  readonly app?: string
  readonly agoMs: number
  readonly openedAgoMs?: number
  readonly channelId?: string
  readonly chatTitle?: string
}

export const sampleAgentExecution = "sample-agent"

export interface SeededArtifact {
  readonly sessionId?: string
  readonly file: FilePart
  readonly text: string
  readonly listed?: SeededListing
  readonly comments: readonly {
    readonly quote?: string
    readonly text: string
    readonly by: "person" | "agent"
    readonly replies: readonly string[]
  }[]
  readonly edits?: readonly { readonly text: string; readonly forComment?: number }[]
}

interface Held {
  readonly sessionId?: string
  readonly listed?: SeededListing
  renamed?: true
  versions: { version: ArtifactVersion; text: string }[]
  comments: ArtifactComment[]
  change: number
  gone: boolean
}

export interface InMemoryArtifacts extends ArtifactSource, ArtifactChanges {
  bytes(digest: string): string | undefined
  text(artifactId: string): string | undefined
  publish(key: ArtifactKey, text: string, by: "person" | "agent"): number
  unpublish(key: ArtifactKey): void
  add(artifact: { readonly name: string; readonly channelId?: string }): LibraryWireRow
  rename(key: Pick<ArtifactKey, "artifactId">, from: string, name: string): boolean
  moved(key: Pick<ArtifactKey, "artifactId">): number
  copy(from: string, to: string, channelId?: string): void
}

const person: ArtifactAuthor = { kind: "person", person: "you", personName: "You" }
const agent: ArtifactAuthor = {
  kind: "agent",
  person: "you",
  personName: "You",
  executionId: sampleAgentExecution,
}
const encoder = new TextEncoder()

export function anchorIn(text: string, start: number, end: number): ArtifactAnchor {
  return {
    quote: text.slice(start, end),
    prefix: text.slice(
      Math.max(0, start - artifactBounds.anchorContextCharacters),
      start,
    ),
    suffix: text.slice(end, end + artifactBounds.anchorContextCharacters),
  }
}

export function inMemoryArtifacts({
  seeds,
  now,
  digestOf,
  folderOf = () => undefined,
}: {
  seeds: readonly SeededArtifact[]
  now: () => number
  digestOf: (artifactId: string, version: number) => string
  folderOf?: (artifact: { gatewayId: string; artifactId: string }) => string | undefined
}): InMemoryArtifacts {
  const held = new Map<string, Held>()
  const opens = new Map<string, number>()
  const receipts = new Map<string, { version: number; change: number }>()
  const listeners = new Set<(change: ArtifactChange) => void>()
  let added = 0

  const versionOf = (
    file: Pick<FilePart, "artifactId" | "name" | "mediaType">,
    version: number,
    text: string,
    author: ArtifactAuthor,
  ): ArtifactVersion => ({
    artifactId: file.artifactId,
    version,
    name: file.name,
    digest: digestOf(file.artifactId, version),
    mediaType: file.mediaType,
    size: encoder.encode(text).byteLength,
    author,
    recordedAt: now(),
  })

  for (const seed of seeds) {
    const comments = seed.comments.map((comment, index): ArtifactComment => {
      const at = comment.quote ? seed.text.indexOf(comment.quote) : -1
      return {
        commentId: `${seed.file.artifactId}-c${index}`,
        version: 1,
        ...(comment.quote && at >= 0
          ? { anchor: anchorIn(seed.text, at, at + comment.quote.length) }
          : {}),
        outdated: false,
        author: comment.by === "agent" ? agent : person,
        text: comment.text,
        createdAt: now(),
        replies: comment.replies.map((reply, at) => ({
          replyId: `${seed.file.artifactId}-c${index}-r${at}`,
          author: agent,
          text: reply,
          createdAt: now(),
        })),
        resolved: false,
      }
    })
    held.set(seed.file.artifactId, {
      ...(seed.sessionId === undefined ? {} : { sessionId: seed.sessionId }),
      ...(seed.listed ? { listed: seed.listed } : {}),
      versions: [
        { version: versionOf(seed.file, 1, seed.text, agent), text: seed.text },
        ...(seed.edits ?? []).map((edit, at) => ({
          version: {
            ...versionOf(seed.file, at + 2, edit.text, agent),
            ...(edit.forComment === undefined
              ? {}
              : { commentId: `${seed.file.artifactId}-c${edit.forComment}` }),
          },
          text: edit.text,
        })),
      ],
      comments,
      change: 1 + comments.length + (seed.edits?.length ?? 0),
      gone: false,
    })
  }

  const find = (key: ArtifactKey) => {
    const found = held.get(key.artifactId)
    if (!found || found.gone) throw new ArtifactRefused("not-found")
    return found
  }
  const tell = (key: ArtifactKey, change: ArtifactChange) => {
    for (const listener of listeners) listener({ ...change, key })
  }
  const newestOf = (found: Held) => {
    const newest = found.versions.at(-1)
    if (!newest) throw new ArtifactRefused("not-found")
    return newest
  }

  const shownOf = (found: Held): ArtifactVersion => {
    const { version, text } = newestOf(found)
    const title =
      found.renamed || artifactKindOf(version) !== "document"
        ? undefined
        : firstLineOf(text)
    return title === undefined ? version : { ...version, title }
  }

  const publish = (key: ArtifactKey, text: string, by: "person" | "agent") => {
    const found = find(key)
    const newest = newestOf(found)
    if (newest.text === text) return newest.version.version
    const version = newest.version.version + 1
    found.versions.push({
      version: versionOf(newest.version, version, text, by === "agent" ? agent : person),
      text,
    })
    found.change += 1
    for (const comment of found.comments)
      if (comment.anchor) {
        const outdated = !text.includes(comment.anchor.quote)
        if (outdated !== comment.outdated)
          found.comments = found.comments.map((entry) =>
            entry === comment ? { ...entry, outdated } : entry,
          )
      }
    tell(key, { kind: "changed", key, change: found.change })
    return version
  }

  const commentWrite = (
    key: ArtifactKey,
    requestId: string,
    write: (found: Held) => ArtifactComment | undefined,
  ) => {
    const known = receipts.get(`${key.artifactId}\n${requestId}`)
    let found: Held
    try {
      found = find(key)
    } catch {
      return { refused: "comment-target-gone" as const }
    }
    const comment = write(found)
    if (!comment) return { refused: "comment-target-gone" as const }
    if (!known) {
      found.change += 1
      receipts.set(`${key.artifactId}\n${requestId}`, {
        version: 0,
        change: found.change,
      })
      tell(key, { kind: "changed", key, change: found.change })
    }
    return { commentId: comment.commentId, change: found.change }
  }

  return {
    copy(from, to, channelId) {
      const { version, text } = newestOf(
        find({ gatewayId: LOCAL_GATEWAY_ID, artifactId: from }),
      )
      const file = { artifactId: to, name: version.name, mediaType: version.mediaType }
      held.set(to, {
        listed: {
          kind: "page",
          reach: "own",
          publisher: "person",
          agoMs: 0,
          ...(channelId === undefined ? {} : { channelId }),
        },
        versions: [{ version: versionOf(file, 1, text, person), text }],
        comments: [],
        change: 1,
        gone: false,
      })
    },
    bytes(digest) {
      for (const found of held.values())
        for (const entry of found.versions)
          if (entry.version.digest === digest) return entry.text
      return undefined
    },
    text: (artifactId) => held.get(artifactId)?.versions.at(-1)?.text,
    publish,
    unpublish(key) {
      const found = find(key)
      found.gone = true
      found.change += 1
      tell(key, { kind: "removed", key })
    },
    async newest(key) {
      const found = find(key)
      return {
        version: shownOf(found),
        named: found.renamed === true,
        edits: threadEditsOf(found.versions.map((entry) => entry.version)),
        change: found.change,
        editable: key.sessionId !== undefined && found.sessionId !== undefined,
      }
    },
    async comments(key) {
      const found = find(key)
      return { comments: found.comments, change: found.change }
    },
    async comment(key, requestId, { version, anchor, text }) {
      return commentWrite(key, requestId, (found) => {
        const known = found.comments.find((entry) => entry.commentId === requestId)
        if (known) return known
        const comment: ArtifactComment = {
          commentId: requestId,
          version,
          ...(anchor ? { anchor } : {}),
          outdated: false,
          author: person,
          text,
          createdAt: now(),
          replies: [],
          resolved: false,
        }
        found.comments = [...found.comments, comment]
        return comment
      })
    },
    async reply(key, requestId, commentId, text) {
      return commentWrite(key, requestId, (found) => {
        const thread = found.comments.find((entry) => entry.commentId === commentId)
        if (!thread) return undefined
        if (thread.replies.some((reply) => reply.replyId === requestId)) return thread
        const next = {
          ...thread,
          replies: [
            ...thread.replies,
            { replyId: requestId, author: person, text, createdAt: now() },
          ],
        }
        found.comments = found.comments.map((entry) => (entry === thread ? next : entry))
        return next
      })
    },
    async resolve(key, requestId, commentId, resolved) {
      return commentWrite(key, requestId, (found) => {
        const thread = found.comments.find((entry) => entry.commentId === commentId)
        if (!thread) return undefined
        const next = { ...thread, resolved }
        found.comments = found.comments.map((entry) => (entry === thread ? next : entry))
        return next
      })
    },
    add({ name, channelId }) {
      added += 1
      const artifactId = `added-${added}`
      const text = "\n"
      const version = versionOf(
        { artifactId, name, mediaType: "text/markdown" },
        1,
        text,
        person,
      )
      const listed: SeededListing = {
        kind: "document",
        reach: "own",
        publisher: "person",
        agoMs: 0,
        ...(channelId === undefined ? {} : { channelId }),
      }
      held.set(artifactId, {
        listed,
        versions: [{ version, text }],
        comments: [],
        change: 1,
        gone: false,
      })
      const { mediaType: mimeType, size, digest, recordedAt } = version
      return {
        artifactId,
        name,
        mediaType: mimeType,
        kind: "document",
        size,
        version: 1,
        digest,
        recordedAtMs: recordedAt,
        publisher: "person",
        reach: "own",
        revision: 1,
        ...(channelId === undefined ? {} : { channelId }),
      }
    },
    rename({ artifactId }, from, name) {
      const found = held.get(artifactId)
      if (!found || found.gone || newestOf(found).version.name !== from) return false
      found.renamed = true
      found.versions = found.versions.map((each) => ({
        ...each,
        version: { ...each.version, name },
      }))
      found.change += 1
      return true
    },
    moved({ artifactId }) {
      const found = held.get(artifactId)
      if (!found) return 1
      found.change += 1
      return found.change
    },
    async library(gatewayId, ask) {
      if (gatewayId !== LOCAL_GATEWAY_ID) return { rows: [], whole: true }
      const query = ask.query?.toLocaleLowerCase()
      const recent = ask.sort === "recent"
      const everyFacet = [...held.values()]
        .flatMap((found): LibraryWireRow[] => {
          const listed = found.listed
          if (!listed || found.gone) return []
          const newest = shownOf(found)
          const folderId = folderOf({
            gatewayId,
            artifactId: newest.artifactId,
          })
          const recordedAt = now() - listed.agoMs
          const openedAt =
            opens.get(newest.artifactId) ??
            (listed.openedAgoMs === undefined ? undefined : now() - listed.openedAgoMs)
          return [
            {
              ...(found.sessionId === undefined
                ? {}
                : { conversationId: parseQualifiedId(found.sessionId).rawId }),
              artifactId: newest.artifactId,
              name: newest.name,
              ...(newest.title === undefined ? {} : { title: newest.title }),
              mediaType: newest.mediaType,
              kind: listed.kind,
              size: newest.size,
              version: newest.version,
              digest: newest.digest,
              recordedAtMs: recordedAt,
              revision: found.change,
              ...(openedAt !== undefined ? { openedAt } : {}),
              ...(recent
                ? {
                    recentAt:
                      openedAt !== undefined && openedAt > recordedAt
                        ? openedAt
                        : recordedAt,
                  }
                : {}),
              publisher: listed.publisher,
              ...(listed.app ? { app: listed.app } : {}),
              reach: listed.reach,
              ...(listed.channelId ? { channelId: listed.channelId } : {}),
              ...(folderId ? { folderId } : {}),
              ...(listed.chatTitle ? { chatTitle: listed.chatTitle } : {}),
            },
          ]
        })
        .filter(
          (row) =>
            (ask.channelId === undefined || row.channelId === ask.channelId) &&
            (ask.folderId === undefined || row.folderId === ask.folderId) &&
            (ask.reach === undefined || row.reach === ask.reach) &&
            (query === undefined ||
              [row.name, row.title ?? ""].some((words) =>
                words.toLocaleLowerCase().includes(query),
              )),
        )
      const everyKind = everyFacet.filter(
        (row) => ask.app === undefined || row.app === ask.app,
      )
      const everyApp = everyFacet.filter(
        (row) => ask.kind === undefined || row.kind === ask.kind,
      )
      const rows = everyKind
        .filter((row) => ask.kind === undefined || row.kind === ask.kind)
        .sort((a, b) =>
          recent
            ? (b.recentAt ?? 0) - (a.recentAt ?? 0)
            : b.recordedAtMs - a.recordedAtMs,
        )
      const from = ask.cursor?.seq ?? 0
      const page: LibraryPage = {
        rows: rows.slice(from, from + ask.limit),
        ...(from + ask.limit < rows.length
          ? {
              next: {
                incarnation: "sample",
                seq: from + ask.limit,
                ...(recent ? { at: rows[from + ask.limit - 1]?.recentAt ?? 0 } : {}),
              },
            }
          : {}),
        whole: true,
        ...(ask.cursor
          ? {}
          : {
              kinds: libraryKinds.filter((kind) =>
                everyKind.some((row) => row.kind === kind),
              ),
              apps: [
                ...new Set(
                  everyApp.flatMap((row) => (row.app === undefined ? [] : [row.app])),
                ),
              ].sort(),
            }),
      }
      return page
    },
    async opened(key) {
      const found = held.get(key.artifactId)
      if (found?.listed && !found.gone) opens.set(key.artifactId, now())
    },
    async revise(key, commit) {
      const receipt = receipts.get(`${key.artifactId}\n${commit.requestId}`)
      if (receipt)
        return { kind: "committed", version: receipt.version, change: receipt.change }
      let found: Held
      try {
        found = find(key)
      } catch {
        return { kind: "refused", refusal: "not-found" }
      }
      if (newestOf(found).version.version !== commit.baseVersion) return { kind: "stale" }
      if (found.versions.length >= artifactBounds.versions)
        return { kind: "refused", refusal: "version-cap" }
      const version = publish(key, commit.text, "person")
      receipts.set(`${key.artifactId}\n${commit.requestId}`, {
        version,
        change: found.change,
      })
      return { kind: "committed", version, change: found.change }
    },
    follow(key, listener) {
      const filtered = (change: ArtifactChange) => {
        if (sameArtifact(change.key, key)) listener(change)
      }
      listeners.add(filtered)
      return () => {
        listeners.delete(filtered)
      }
    },
  }
}
