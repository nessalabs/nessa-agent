import {
  NessaRpcError,
  type ArtifactsApi,
  type AttachmentApi,
  type NessaClientEvents,
} from "@nessa/client"
import { AttachmentStagingError, sha256Digest, stageFile } from "../../../../conversation"
import type { ArtifactSource } from "../../application/ports"
import {
  ArtifactRefused,
  type ArtifactAuthor,
  type ArtifactComment,
  type ArtifactCommentAnswer,
  type ArtifactKey,
  type ArtifactRefusal,
  type ArtifactVersion,
} from "../../model/artifacts"
import { parseQualifiedId } from "../../model/gateway-id"

type ConversationArtifact = Awaited<ReturnType<ArtifactsApi["get"]>>["artifact"]
type WireComment = Awaited<ReturnType<ArtifactsApi["comment"]>>["comment"]
type ArtifactActor = WireComment["author"]
type ArtifactChanged = NessaClientEvents["artifact.changed"]

export interface ArtifactsClient {
  readonly artifacts: ArtifactsApi
  readonly attachments: Pick<AttachmentApi, "begin" | "upload">
  on(event: "artifact.changed", handler: (change: ArtifactChanged) => void): () => void
}

export function asArtifactsClient(client: object): ArtifactsClient {
  const candidate = client as Partial<ArtifactsClient>
  if (candidate.artifacts === undefined || candidate.attachments === undefined)
    throw new ArtifactRefused("unavailable")
  return candidate as ArtifactsClient
}

const refusals: Readonly<Record<string, ArtifactRefusal>> = {
  artifact_not_found: "not-found",
  stale_version: "stale-version",
  replace_required: "replace-required",
  not_a_document: "not-a-document",
  version_cap: "version-cap",
  quota: "quota",
  outputs_full: "outputs-full",
  comment_target_gone: "comment-target-gone",
  rate_limited: "rate-limited",
  method_unavailable: "unavailable",
}

function refusalOf(error: unknown): ArtifactRefusal | undefined {
  if (!(error instanceof NessaRpcError)) return undefined
  return Object.hasOwn(refusals, error.code) ? refusals[error.code] : undefined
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

function stagingRefusalOf(error: unknown): ArtifactRefusal | undefined {
  if (error instanceof ArtifactRefused) return error.refusal
  if (error instanceof AttachmentStagingError) return stagingRefusals[error.reason]
  return undefined
}

function authorOf(actor: ArtifactActor): ArtifactAuthor {
  return {
    kind: actor.kind,
    person: actor.person,
    ...(actor.personName ? { personName: actor.personName } : {}),
    ...(actor.executionId ? { executionId: actor.executionId } : {}),
  }
}

export function artifactVersionOf(record: ConversationArtifact): ArtifactVersion {
  return {
    artifactId: record.artifactId,
    version: record.version,
    name: record.name,
    digest: record.digest,
    mimeType: record.mimeType,
    size: record.size,
    author: authorOf(record.actor),
    recordedAt: record.recordedAt,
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

export function artifactsGateway(
  client: (gatewayId: string) => Promise<ArtifactsClient>,
  wait: (ms: number) => Promise<void>,
): ArtifactSource {
  const on = async (key: ArtifactKey) => {
    const { gatewayId, rawId } = parseQualifiedId(key.sessionId)
    return { api: await client(gatewayId), conversationId: rawId }
  }
  const reading = async <T>(run: () => Promise<T>): Promise<T> => {
    try {
      return await run()
    } catch (error) {
      throw new ArtifactRefused(refusalOf(error) ?? "unavailable")
    }
  }
  const commentWrite = async (
    run: () => Promise<{ comment: WireComment; change: number }>,
  ): Promise<ArtifactCommentAnswer> => {
    try {
      const answer = await run()
      return { comment: commentOf(answer.comment), change: answer.change }
    } catch (error) {
      return { refused: refusalOf(error) ?? "unavailable" }
    }
  }
  return {
    newest: (key) =>
      reading(async () => {
        const { api, conversationId } = await on(key)
        const answer = await api.artifacts.get({
          conversationId,
          artifactId: key.artifactId,
        })
        return { version: artifactVersionOf(answer.artifact), change: answer.change }
      }),
    comments: (key) =>
      reading(async () => {
        const { api, conversationId } = await on(key)
        const answer = await api.artifacts.comments({
          conversationId,
          artifactId: key.artifactId,
        })
        return { comments: answer.comments.map(commentOf), change: answer.change }
      }),
    comment: (key, requestId, { version, anchor, text }) =>
      commentWrite(async () => {
        const { api, conversationId } = await on(key)
        return api.artifacts.comment({
          conversationId,
          requestId,
          artifactId: key.artifactId,
          version,
          ...(anchor ? { anchor } : {}),
          text,
        })
      }),
    reply: (key, requestId, commentId, text) =>
      commentWrite(async () => {
        const { api, conversationId } = await on(key)
        return api.artifacts.reply({
          conversationId,
          requestId,
          artifactId: key.artifactId,
          commentId,
          text,
        })
      }),
    resolve: (key, requestId, commentId, resolved) =>
      commentWrite(async () => {
        const { api, conversationId } = await on(key)
        return api.artifacts.resolve({
          conversationId,
          requestId,
          artifactId: key.artifactId,
          commentId,
          resolved,
        })
      }),
    async revise(key, commit) {
      try {
        const { api, conversationId } = await on(key)
        const bytes = new Blob([commit.text], { type: commit.mimeType })
        const stored = await stageFile(
          () => api.attachments,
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
        const answer = await api.artifacts.revise({
          conversationId,
          requestId: commit.requestId,
          artifactId: key.artifactId,
          baseVersion: commit.baseVersion,
          upload,
          replace: commit.replace,
        })
        return { kind: "committed", version: answer.version, change: answer.change }
      } catch (error) {
        const refusal = refusalOf(error) ?? stagingRefusalOf(error)
        if (refusal === "stale-version") return { kind: "stale" }
        if (refusal) return { kind: "refused", refusal }
        return { kind: "lost" }
      }
    },
    follow(sessionId, listener) {
      const { gatewayId, rawId } = parseQualifiedId(sessionId)
      let stop: (() => void) | undefined
      let stopped = false
      void client(gatewayId)
        .then((api) => {
          if (stopped) return
          stop = api.on("artifact.changed", (change) => {
            if (change.conversationId !== rawId) return
            const key = { sessionId, artifactId: change.artifactId }
            if (change.kind === "unpublished")
              listener({ kind: "removed", key, change: change.change })
            else if (change.kind === "comments")
              listener({ kind: "comments", key, change: change.change })
            else if (change.version !== undefined)
              listener({
                kind: "version",
                key,
                version: change.version,
                change: change.change,
              })
          })
        })
        .catch(() => undefined)
      return () => {
        stopped = true
        stop?.()
      }
    },
  }
}
