import { refusalCode, type ClientGroups } from "@nessa/client/internal"
import {
  AttachmentStagingError,
  sha256Digest,
  stageFile,
  type UploadingClient,
} from "../../../../conversation"
import type { ArtifactSource } from "../../application/ports"
import {
  ArtifactRefused,
  type ArtifactAuthor,
  type ArtifactComment,
  type ArtifactCommentAnswer,
  type ArtifactKey,
  type ArtifactRefusal,
  type ArtifactVersion,
  threadEditsOf,
} from "../../model/artifacts"
import {
  libraryKindOf,
  LibraryRefused,
  type LibraryAsk,
  type LibraryRefusal,
} from "../../model/artifact-library"
import { parseQualifiedId } from "../../model/gateway-id"
import { readAllComments } from "./artifact-comment-pages"
import { withOrWithoutChat } from "./without-chat"
import { channelIdFrom, gatewayChannelRef } from "./gateway-views"

type ConversationArtifact = Awaited<
  ReturnType<ClientGroups["artifacts"]["get"]>
>["artifact"]
type WireComment = Awaited<ReturnType<ClientGroups["artifacts"]["addComment"]>>["comment"]
type ArtifactActor = WireComment["author"]

type ArtifactCalls = Pick<
  ClientGroups["artifacts"],
  | "listVersions"
  | "listComments"
  | "listReplies"
  | "addComment"
  | "addReply"
  | "resolveComment"
  | "list"
  | "markOpened"
  | "addVersion"
>

export interface ArtifactsClient {
  readonly calls: UploadingClient["calls"] & { readonly artifacts: ArtifactCalls }
  readonly files: UploadingClient["files"]
}

const refusals: Readonly<Record<string, ArtifactRefusal>> = {
  artifact_not_found: "not-found",
  conversation_not_found: "not-found",
  conversation_deleted: "not-found",
  stale_version: "stale-version",
  replace_required: "replace-required",
  not_a_document: "not-a-document",
  version_cap: "version-cap",
  quota: "quota",
  outputs_full: "outputs-full",
  comment_target_gone: "comment-target-gone",
  rate_limited: "rate-limited",
  method_unavailable: "unavailable",
  unknown_method: "unavailable",
}

function refusalOf(error: unknown): ArtifactRefusal | undefined {
  const code = refusalCode(error)
  return code !== undefined && Object.hasOwn(refusals, code) ? refusals[code] : undefined
}

const stagingRefusals: Readonly<
  Record<AttachmentStagingError["reason"], ArtifactRefusal | undefined>
> = {
  "too-large": "quota",
  "conversation-deleted": "not-found",
  "unsupported-image": "unavailable",
  "image-input-unsupported": "unavailable",
  rejected: "unavailable",
  busy: undefined,
  interrupted: undefined,
  unavailable: undefined,
}

const libraryRefusals: Readonly<Record<string, LibraryRefusal>> = {
  forbidden: "forbidden",
  temporarily_unavailable: "unavailable",
  method_unavailable: "unavailable",
  unknown_method: "unavailable",
}

function libraryRefusalOf(error: unknown, ask: LibraryAsk): LibraryRefusal {
  if (error instanceof LibraryRefused) return error.refusal
  const code = refusalCode(error)
  if (code === "invalid_request") return ask.cursor ? "stale-cursor" : "failed"
  return code !== undefined && Object.hasOwn(libraryRefusals, code)
    ? libraryRefusals[code]
    : "failed"
}

function wireAskOf(ask: LibraryAsk): LibraryAsk {
  return ask.channelId === undefined
    ? ask
    : { ...ask, channelId: gatewayChannelRef(ask.channelId) }
}

function revisingRefusalOf(error: unknown): ArtifactRefusal | undefined {
  return error instanceof AttachmentStagingError
    ? stagingRefusals[error.reason]
    : refusalOf(error)
}

function authorOf(actor: ArtifactActor): ArtifactAuthor {
  return {
    kind: actor.kind,
    person: actor.person,
    ...(actor.personName ? { personName: actor.personName } : {}),
    ...(actor.executionId ? { executionId: actor.executionId } : {}),
    ...(actor.app ? { app: actor.app } : {}),
  }
}

export function artifactVersionOf(record: ConversationArtifact): ArtifactVersion {
  return {
    artifactId: record.artifactId,
    version: record.version,
    name: record.name,
    ...(record.title === undefined ? {} : { title: record.title }),
    digest: record.digest,
    mimeType: record.mimeType,
    size: record.size,
    author:
      record.source.kind === "app" && record.source.app !== undefined
        ? { ...authorOf(record.actor), app: record.source.app }
        : authorOf(record.actor),
    recordedAt: record.recordedAt,
    ...(record.commentId ? { commentId: record.commentId } : {}),
  }
}

function commentOf(comment: WireComment): ArtifactComment {
  return {
    commentId: comment.commentId,
    version: comment.version,
    ...(comment.anchor ? { anchor: comment.anchor } : {}),
    outdated: comment.outdated,
    author: authorOf(comment.author),
    text: comment.text,
    createdAt: comment.createdAt,
    replies: comment.replies.map((reply) => ({
      replyId: reply.replyId,
      author: authorOf(reply.author),
      text: reply.text,
      createdAt: reply.createdAt,
    })),
    resolved: comment.resolved,
  }
}

interface ArtifactTarget {
  readonly conversationId?: string
  readonly artifactId: string
}

export function artifactsGateway(
  client: (gatewayId: string) => Promise<ArtifactsClient>,
  wait: (ms: number) => Promise<void>,
): ArtifactSource {
  const through = async <T>(
    key: ArtifactKey,
    run: (artifacts: ArtifactCalls, target: ArtifactTarget) => Promise<T>,
  ): Promise<T> => {
    const { artifacts } = (await client(key.gatewayId)).calls
    const { artifactId } = key
    return withOrWithoutChat(
      key,
      (conversationId) => run(artifacts, { conversationId, artifactId }),
      () => run(artifacts, { artifactId }),
      (error) => refusalOf(error) === "not-found",
    )
  }
  const reading = async <T>(run: () => Promise<T>): Promise<T> => {
    try {
      return await run()
    } catch (error) {
      if (error instanceof ArtifactRefused) throw error
      throw new ArtifactRefused(refusalOf(error) ?? "unavailable")
    }
  }
  const commentWrite = async (
    run: () => Promise<{ comment: WireComment; change: number }>,
  ): Promise<ArtifactCommentAnswer> => {
    try {
      const answer = await run()
      return { commentId: answer.comment.commentId, change: answer.change }
    } catch (error) {
      return { refused: refusalOf(error) ?? "unavailable" }
    }
  }
  return {
    newest: (key) =>
      reading(() =>
        through(key, async (artifacts, target) => {
          const answer = await everyVersion(artifacts, target)
          const versions = answer.versions.map(artifactVersionOf)
          const version = versions.at(-1)
          if (!version) throw new ArtifactRefused("not-found")
          return {
            version,
            edits: threadEditsOf(versions),
            change: answer.change,
            editable: target.conversationId !== undefined,
          }
        }),
      ),
    comments: (key) =>
      reading(() =>
        through(key, async (artifacts, target) => {
          const listed = await readAllComments({
            threads: (cursor) =>
              artifacts.listComments({
                ...target,
                ...(cursor === undefined ? {} : { cursor }),
              }),
            replies: (commentId, before) =>
              artifacts.listReplies({ ...target, commentId, before }),
          })
          return { comments: listed.comments.map(commentOf), change: listed.change }
        }),
      ),
    comment: (key, requestId, { version, anchor, text }) =>
      commentWrite(() =>
        through(key, (artifacts, target) =>
          artifacts.addComment(
            { ...target, version, ...(anchor ? { anchor } : {}), text },
            { requestId },
          ),
        ),
      ),
    reply: (key, requestId, commentId, text) =>
      commentWrite(() =>
        through(key, (artifacts, target) =>
          artifacts.addReply({ ...target, commentId, text }, { requestId }),
        ),
      ),
    resolve: (key, requestId, commentId, resolved) =>
      commentWrite(() =>
        through(key, (artifacts, target) =>
          artifacts.resolveComment({ ...target, commentId, resolved }, { requestId }),
        ),
      ),
    async library(gatewayId, ask) {
      try {
        const { calls } = await client(gatewayId)
        const page = await calls.artifacts.list(wireAskOf(ask))
        if (ask.sort === "recent" && page.rows.some((row) => row.recentAt === undefined))
          throw new LibraryRefused("failed")
        return {
          rows: page.rows.map(({ place, ...row }) => ({
            ...row,
            kind: libraryKindOf(row.kind),
            channelId: channelIdFrom(row.channelId),
            ...(place?.folderId === undefined ? {} : { folderId: place.folderId }),
          })),
          ...(page.next ? { next: page.next } : {}),
          whole: page.whole,
          ...(page.kinds ? { kinds: page.kinds.map(libraryKindOf) } : {}),
          ...(page.apps ? { apps: page.apps } : {}),
        }
      } catch (error) {
        throw new LibraryRefused(libraryRefusalOf(error, ask), { cause: error })
      }
    },
    async opened(key) {
      try {
        await through(key, (artifacts, target) => artifacts.markOpened(target))
      } catch {
        return
      }
    },
    async revise(key, commit) {
      if (key.sessionId === undefined) return { kind: "refused", refusal: "not-found" }
      try {
        const api = await client(key.gatewayId)
        const conversationId = parseQualifiedId(key.sessionId).rawId
        const bytes = new Blob([commit.text], { type: commit.mimeType })
        const stored = await stageFile(
          () => api,
          conversationId,
          {
            digest: await sha256Digest(bytes),
            mimeType: commit.mimeType,
            size: bytes.size,
            name: key.artifactId,
          },
          bytes,
          { signal: new AbortController().signal, wait },
        )
        const upload = { digest: stored.digest, size: stored.size }
        const answer = await api.calls.artifacts.addVersion(
          {
            conversationId,
            artifactId: key.artifactId,
            baseVersion: commit.baseVersion,
            upload,
            replace: commit.replace,
          },
          { requestId: commit.requestId },
        )
        return { kind: "committed", version: answer.version, change: answer.change }
      } catch (error) {
        const refusal = revisingRefusalOf(error)
        if (refusal === "stale-version") return { kind: "stale" }
        if (refusal) return { kind: "refused", refusal }
        return { kind: "lost" }
      }
    },
  }
}

async function everyVersion(
  artifacts: Pick<ArtifactCalls, "listVersions">,
  target: ArtifactTarget,
): Promise<{
  readonly versions: readonly ConversationArtifact[]
  readonly change: number
}> {
  const versions: ConversationArtifact[] = []
  for (;;) {
    const after = versions.at(-1)?.version
    const page = await artifacts.listVersions({
      ...target,
      ...(after === undefined ? {} : { after }),
    })
    versions.push(...page.versions)
    if (!page.more || page.versions.length === 0) return { versions, change: page.change }
  }
}
