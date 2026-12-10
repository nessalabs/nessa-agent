import type { ArtifactSource } from "../../application/ports"
import {
  ArtifactRefused,
  type ArtifactAnchor,
  type ArtifactAuthor,
  type ArtifactChange,
  type ArtifactComment,
  type ArtifactKey,
  type ArtifactVersion,
} from "../../model/artifacts"
import type { FilePart } from "../../model/transcript"

export interface SeededArtifact {
  readonly sessionId: string
  readonly file: FilePart
  readonly text: string
  readonly comments: readonly {
    readonly quote?: string
    readonly text: string
    readonly by: "person" | "agent"
    readonly replies: readonly string[]
  }[]
}

interface Held {
  readonly sessionId: string
  readonly versions: { version: ArtifactVersion; text: string }[]
  comments: ArtifactComment[]
  change: number
  gone: boolean
}

export interface InMemoryArtifacts extends ArtifactSource {
  bytes(digest: string): string | undefined
  publish(key: ArtifactKey, text: string, by: "person" | "agent"): number
  unpublish(key: ArtifactKey): void
}

const person: ArtifactAuthor = { kind: "person", person: "you", personName: "You" }
const agent: ArtifactAuthor = { kind: "agent", person: "you", personName: "You" }
const encoder = new TextEncoder()

export function anchorIn(text: string, start: number, end: number): ArtifactAnchor {
  return {
    quote: text.slice(start, end),
    prefix: text.slice(Math.max(0, start - 32), start),
    suffix: text.slice(end, end + 32),
  }
}

export function inMemoryArtifacts({
  seeds,
  now,
  digestOf,
}: {
  seeds: readonly SeededArtifact[]
  now: () => number
  digestOf: (artifactId: string, version: number) => string
}): InMemoryArtifacts {
  const held = new Map<string, Held>()
  const receipts = new Map<string, { version: number; change: number }>()
  const listeners = new Set<(change: ArtifactChange) => void>()

  const versionOf = (
    file: Pick<FilePart, "artifactId" | "name" | "mimeType">,
    version: number,
    text: string,
    author: ArtifactAuthor,
  ): ArtifactVersion => ({
    artifactId: file.artifactId,
    version,
    name: file.name,
    digest: digestOf(file.artifactId, version),
    mimeType: file.mimeType,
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
      sessionId: seed.sessionId,
      versions: [{ version: versionOf(seed.file, 1, seed.text, agent), text: seed.text }],
      comments,
      change: 1 + comments.length,
      gone: false,
    })
  }

  const find = (key: ArtifactKey) => {
    const found = held.get(key.artifactId)
    if (!found || found.gone) throw new ArtifactRefused("not-found")
    return found
  }
  const tell = (key: ArtifactKey, change: ArtifactChange) => {
    for (const listener of listeners)
      listener({ ...change, key: { ...key, sessionId: key.sessionId } })
  }
  const newestOf = (found: Held) => {
    const newest = found.versions.at(-1)
    if (!newest) throw new ArtifactRefused("not-found")
    return newest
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
    tell(key, { kind: "version", key, version, change: found.change })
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
      receipts.set(`${key.artifactId}\n${requestId}`, { version: 0, change: found.change })
      tell(key, { kind: "comments", key, change: found.change })
    }
    return { comment, change: found.change }
  }

  return {
    bytes(digest) {
      for (const found of held.values())
        for (const entry of found.versions)
          if (entry.version.digest === digest) return entry.text
      return undefined
    },
    publish,
    unpublish(key) {
      const found = find(key)
      found.gone = true
      found.change += 1
      tell(key, { kind: "removed", key, change: found.change })
    },
    async newest(key) {
      const found = find(key)
      return { version: newestOf(found).version, change: found.change }
    },
    async text(key, version) {
      const found = find(key)
      const entry = found.versions.find(
        (candidate) => candidate.version.version === version.version,
      )
      if (!entry) throw new ArtifactRefused("not-found")
      return entry.text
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
      if (found.versions.length >= 200) return { kind: "refused", refusal: "version-cap" }
      const version = publish(key, commit.text, "person")
      receipts.set(`${key.artifactId}\n${commit.requestId}`, {
        version,
        change: found.change,
      })
      return { kind: "committed", version, change: found.change }
    },
    follow(sessionId, listener) {
      const filtered = (change: ArtifactChange) => {
        if (held.get(change.key.artifactId)?.sessionId === sessionId)
          listener({ ...change, key: { ...change.key, sessionId } })
      }
      listeners.add(filtered)
      return () => {
        listeners.delete(filtered)
      }
    },
  }
}

