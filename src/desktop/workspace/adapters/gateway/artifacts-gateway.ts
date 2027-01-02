import {
  refusalCode,
  type ArtifactLibraryCursor,
  type ArtifactLibraryRow,
  type ArtifactsListParams,
  type ClientGroups,
} from "@nessa/client/internal"
import {
  AttachmentStagingError,
  sha256Digest,
  stageFile,
  type UploadingClient,
} from "../../../../conversation"
import type { ArtifactSource } from "../../application/ports"
import {
  ArtifactRefused,
  type ArtifactAnchor,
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
  type LibraryCursor,
  type LibraryRefusal,
  type LibraryWireRow,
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

export type ArtifactsClient = UploadingClient & { readonly artifacts: ArtifactCalls }

const refusals: Readonly<Record<string, ArtifactRefusal>> = {
  artifact_not_found: "not-found",
  session_not_found: "not-found",
  session_deleted: "not-found",
  revision_moved: "stale-version",
  replace_required: "replace-required",
  not_a_document: "not-a-document",
  version_limit_reached: "version-cap",
  quota: "quota",
  output_limit_reached: "outputs-full",
  comment_target_gone: "comment-target-gone",
  rate_limited: "rate-limited",
  not_supported: "unavailable",
  capabilities_refused: "unavailable",
  attachment_not_found: "unavailable",
  request_reused: "unavailable",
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
  not_allowed: "not_allowed",
  busy: "unavailable",
  not_supported: "unavailable",
}

function libraryRefusalOf(error: unknown, ask: LibraryAsk): LibraryRefusal {
  if (error instanceof LibraryRefused) return error.refusal
  const code = refusalCode(error)
  if (code === "invalid_request") return ask.cursor ? "stale-cursor" : "failed"
  return code !== undefined && Object.hasOwn(libraryRefusals, code)
    ? libraryRefusals[code]
    : "failed"
}

function wireAskOf({
  cursor,
  channelId,
  kind,
  app,
  ...asked
}: LibraryAsk): ArtifactsListParams {
  return {
    ...asked,
    ...(cursor === undefined ? {} : { after: wireCursorOf(cursor) }),
    ...(channelId === undefined ? {} : { projectId: gatewayChannelRef(channelId) }),
    ...(kind === undefined ? {} : { kind }),
    ...(app === undefined ? {} : { plugin: app }),
  }
}

function wireCursorOf({ at, ...place }: LibraryCursor): ArtifactLibraryCursor {
  return { ...place, ...(at === undefined ? {} : { atMs: at }) }
}

function libraryCursorOf({ atMs, ...place }: ArtifactLibraryCursor): LibraryCursor {
  return { ...place, ...(atMs === undefined ? {} : { at: atMs }) }
}

function libraryRowOf({
  sessionId,
  kind,
  plugin,
  projectId,
  place,
  sessionTitle,
  openedAtMs,
  recentAtMs,
  ...row
}: ArtifactLibraryRow): LibraryWireRow {
  return {
    ...row,
    kind: libraryKindOf(kind),
    channelId: channelIdFrom(projectId),
    ...(sessionId === undefined ? {} : { conversationId: sessionId }),
    ...(plugin === undefined ? {} : { app: plugin }),
    ...(place?.folderId === undefined ? {} : { folderId: place.folderId }),
    ...(sessionTitle === undefined ? {} : { chatTitle: sessionTitle }),
    ...(openedAtMs === undefined ? {} : { openedAt: openedAtMs }),
    ...(recentAtMs === undefined ? {} : { recentAt: recentAtMs }),
  }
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
    ...(actor.turnId ? { executionId: actor.turnId } : {}),
    ...(actor.plugin ? { app: actor.plugin } : {}),
  }
}

export function artifactVersionOf(record: ConversationArtifact): ArtifactVersion {
  return {
    artifactId: record.artifactId,
    version: record.version,
    name: record.name,
    ...(record.title === undefined ? {} : { title: record.title }),
    digest: record.digest,
    mediaType: record.mediaType,
    size: record.size,
    author:
      record.source.kind === "plugin" && record.source.plugin !== undefined
        ? { ...authorOf(record.actor), app: record.source.plugin }
        : authorOf(record.actor),
    recordedAt: record.recordedAtMs,
    ...(record.commentId ? { commentId: record.commentId } : {}),
  }
}

function anchorOf(anchor: NonNullable<WireComment["anchor"]>): ArtifactAnchor {
  const hasRelpos =
    typeof anchor.startRelpos === "string" && typeof anchor.endRelpos === "string"
  return {
    quote: anchor.quote,
    prefix: anchor.prefix,
    suffix: anchor.suffix,
    ...(hasRelpos
      ? { startRelpos: anchor.startRelpos, endRelpos: anchor.endRelpos }
      : {}),
  }
}

function wireAnchorOf(anchor: ArtifactAnchor): ArtifactAnchor {
  const hasRelpos =
    typeof anchor.startRelpos === "string" &&
    anchor.startRelpos.length > 0 &&
    typeof anchor.endRelpos === "string" &&
    anchor.endRelpos.length > 0
  return {
    quote: anchor.quote,
    prefix: anchor.prefix,
    suffix: anchor.suffix,
    ...(hasRelpos
      ? { startRelpos: anchor.startRelpos, endRelpos: anchor.endRelpos }
      : {}),
  }
}

function commentOf(comment: WireComment): ArtifactComment {
  return {
    commentId: comment.commentId,
    version: comment.version,
    ...(comment.anchor ? { anchor: anchorOf(comment.anchor) } : {}),
    outdated: comment.outdated,
    author: authorOf(comment.author),
    text: comment.text,
    createdAt: comment.createdAtMs,
    replies: comment.replies.map((reply) => ({
      replyId: reply.replyId,
      author: authorOf(reply.author),
      text: reply.text,
      createdAt: reply.createdAtMs,
    })),
    resolved: comment.resolved,
  }
}

interface ArtifactTarget {
  readonly sessionId?: string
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
    const { artifacts } = await client(key.gatewayId)
    const { artifactId } = key
    return withOrWithoutChat(
      key,
      (conversationId) => run(artifacts, { sessionId: conversationId, artifactId }),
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
    run: () => Promise<{ comment: WireComment; revision: number }>,
  ): Promise<ArtifactCommentAnswer> => {
    try {
      const answer = await run()
      return { commentId: answer.comment.commentId, change: answer.revision }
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
            named: answer.named,
            edits: threadEditsOf(versions),
            change: answer.change,
            editable: target.sessionId !== undefined,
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
                ...(cursor === undefined ? {} : { after: cursor }),
              }),
            replies: (commentId, before) =>
              artifacts.listReplies({ ...target, commentId, after: before }),
          })
          return { comments: listed.comments.map(commentOf), change: listed.change }
        }),
      ),
    comment: (key, requestId, { version, anchor, text }) =>
      commentWrite(() =>
        through(key, (artifacts, target) =>
          artifacts.addComment(
            {
              ...target,
              version,
              ...(anchor ? { anchor: wireAnchorOf(anchor) } : {}),
              text,
            },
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
        const calls = await client(gatewayId)
        const page = await calls.artifacts.list(wireAskOf(ask))
        if (
          ask.sort === "recent" &&
          page.items.some((row) => row.recentAtMs === undefined)
        )
          throw new LibraryRefused("failed")
        return {
          rows: page.items.map(libraryRowOf),
          ...(page.next ? { next: libraryCursorOf(page.next) } : {}),
          whole: page.whole,
          ...(page.kinds ? { kinds: page.kinds.map(libraryKindOf) } : {}),
          ...(page.plugins ? { apps: page.plugins } : {}),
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
        const body = commit.text.length === 0 ? "\n" : commit.text
        const bytes = new Blob([body], { type: commit.mimeType })
        const stored = await stageFile(
          () => api,
          conversationId,
          {
            digest: await sha256Digest(bytes),
            mediaType: commit.mimeType,
            size: bytes.size,
            name: key.artifactId,
          },
          bytes,
          { signal: new AbortController().signal, wait },
        )
        const upload = { digest: stored.digest, size: stored.size }
        const answer = await api.artifacts.addVersion(
          {
            sessionId: conversationId,
            artifactId: key.artifactId,
            ifVersion: commit.baseVersion,
            upload,
            replace: commit.replace,
          },
          { requestId: commit.requestId },
        )
        return { kind: "committed", version: answer.version, change: answer.revision }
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
  readonly named: boolean
}> {
  const versions: ConversationArtifact[] = []
  for (;;) {
    const after = versions.at(-1)?.version
    const page = await artifacts.listVersions({
      ...target,
      ...(after === undefined ? {} : { after }),
    })
    versions.push(...page.items)
    if (!page.more || page.items.length === 0)
      return { versions, change: page.revision, named: page.named }
  }
}
