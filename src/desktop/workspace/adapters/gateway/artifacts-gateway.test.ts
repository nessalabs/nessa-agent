import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { LibraryRefused, type LibraryAsk } from "../../model/artifact-library"
import { artifactIn } from "../../testing"
import type { ClientGroups } from "@nessa/client/internal"
import { artifactsGateway } from "./artifacts-gateway"
import { gatewayChannel } from "./gateway-views"

const chatId = "00000000-0000-4000-8000-000000000001"
const reportId = "a".repeat(32)
const threadId = "b".repeat(32)
const digest = `sha256:${"d".repeat(64)}`

const row = {
  sessionId: chatId,
  artifactId: reportId,
  name: "report.md",
  mediaType: "text/markdown",
  kind: "document",
  size: 10,
  version: 1,
  digest,
  recordedAtMs: 1,
  publisher: "agent",
  reach: "own",
  revision: 1,
} as const

type ArtifactCommentResult = Awaited<ReturnType<ClientGroups["artifacts"]["addComment"]>>
type ConversationArtifact = Awaited<
  ReturnType<ClientGroups["artifacts"]["get"]>
>["artifact"]

const refuses = (code: string) => () => {
  throw refusing(code)
}

function over(answers: Answers) {
  const { calls, asked } = answeringClient(answers)
  const source = artifactsGateway(
    async () => ({ ...calls, files: { upload: unused } }),
    async () => {},
  )
  return { source, asked: () => asked.map(({ params }) => params) }
}

async function unused(): Promise<never> {
  throw new Error("nothing is uploaded here")
}

const library = (answer: NonNullable<Answers["artifacts.list"]>) =>
  over({ "artifacts.list": answer })

const first: LibraryAsk = { sort: "newest", limit: 60 }

describe("library through the gateway adapter", () => {
  it("[LIBRARY-021] names the default project by the gateway's id and gives rows the index's", async () => {
    const { source, asked } = library(() => ({
      items: [row, { ...row, artifactId: "2".repeat(32), projectId: "ch_abcdefghij" }],
      whole: true,
    }))
    const page = await source.library("local", { ...first, channelId: gatewayChannel.id })
    expect(asked()[0]).toMatchObject({ projectId: "default" })
    expect(page.rows.map((each) => each.channelId)).toEqual([
      gatewayChannel.id,
      "ch_abcdefghij",
    ])
  })

  it("[LIBRARY-021] passes a project channel through unchanged", async () => {
    const { source, asked } = library(() => ({ items: [], whole: true }))
    await source.library("local", { ...first, channelId: "ch_abcdefghij" })
    await source.library("local", first)
    expect(asked()).toEqual([{ ...first, projectId: "ch_abcdefghij" }, first])
  })

  it("[PLUGIN-010|unit|library-filters-by-app] asks for an app's artifacts and keeps each row's app and the apps that exist", async () => {
    const { source, asked } = library(() =>
      Promise.resolve({
        items: [{ ...row, publisher: "person", plugin: "student-workspace" }, row],
        whole: true,
        plugins: ["notes", "student-workspace"],
      }),
    )
    const page = await source.library("local", { ...first, app: "student-workspace" })
    expect(asked()[0]).toMatchObject({ plugin: "student-workspace" })
    expect(page.rows.map((each) => each.app)).toEqual(["student-workspace", undefined])
    expect(page.apps).toEqual(["notes", "student-workspace"])
  })

  it("[LIBRARY-024] reads invalid_request as a stale cursor only when a cursor was sent", async () => {
    const { source } = library(refuses("invalid_request"))
    const refusalOf = (ask: LibraryAsk) =>
      source.library("local", ask).then(
        () => "answered",
        (error: unknown) => (error instanceof LibraryRefused ? error.refusal : "thrown"),
      )
    expect(await refusalOf(first)).toBe("failed")
    expect(await refusalOf({ ...first, cursor: { incarnation: "i", seq: 3 } })).toBe(
      "stale-cursor",
    )
  })

  it("[LIBRARY-024] reads not_supported from a shared store as unavailable", async () => {
    const { source } = library(refuses("not_supported"))
    await expect(source.library("local", first)).rejects.toMatchObject({
      refusal: "unavailable",
    })
  })

  it("[LIBRARY-025|unit|a-recent-row-without-its-key-fails-the-page] takes a recent page with a row missing recentAtMs as failed", async () => {
    const { source } = library((params) => ({
      items: [params.sort === "recent" ? row : { ...row, recentAtMs: 5 }],
      whole: true,
    }))
    await expect(
      source.library("local", { ...first, sort: "recent" }),
    ).rejects.toMatchObject({ refusal: "failed" })
    await expect(source.library("local", first)).resolves.toMatchObject({ whole: true })
  })

  it("[LIBRARY-025|unit|the-focus-view-marks-each-artifact-it-shows] tells the artifact's gateway and swallows a refusal", async () => {
    const { source, asked } = over({ "artifacts.markOpened": refuses("not_allowed") })
    await expect(source.opened(artifactIn(chatId, reportId))).resolves.toBeUndefined()
    expect(asked()).toEqual([{ sessionId: chatId, artifactId: reportId }])
  })

  it("[ARTSTORE-011|unit|the-window-reads-without-a-chat-that-is-gone] asks again without the chat only when the chat is what is missing", async () => {
    const asked: unknown[] = []
    const failing = (code: string, alone: () => ArtifactCommentResult) =>
      over({
        "artifacts.addComment": (params) => {
          asked.push(params.sessionId)
          return params.sessionId === undefined ? alone() : refuses(code)()
        },
      }).source
    const comment = { version: 1, text: "Shorter" }
    const written: ArtifactCommentResult = {
      requestId: "r1",
      comment: {
        commentId: threadId,
        artifactId: reportId,
        version: 1,
        outdated: false,
        author: { kind: "person", person: "p", surface: "s" },
        text: "Shorter",
        createdAtMs: 1,
        replies: [],
        replyCount: 0,
        resolved: false,
      },
      revision: 4,
    }
    const kept = failing("session_deleted", () => written)
    expect(await kept.comment(artifactIn(chatId, reportId), "r1", comment)).toEqual({
      commentId: threadId,
      change: 4,
    })
    expect(asked.splice(0)).toEqual([chatId, undefined])
    const busy = failing("rate_limited", () => written)
    expect(await busy.comment(artifactIn(chatId, reportId), "r2", comment)).toEqual({
      refused: "rate-limited",
    })
    expect(asked.splice(0)).toEqual([chatId])
    const gone = failing("artifact_not_found", refuses("invalid_request"))
    expect(await gone.comment(artifactIn(chatId, reportId), "r3", comment)).toEqual({
      refused: "not-found",
    })
    const unsure = failing("session_deleted", refuses("rate_limited"))
    expect(await unsure.comment(artifactIn(chatId, reportId), "r5", comment)).toEqual({
      refused: "rate-limited",
    })
    asked.splice(0)
    await kept.comment({ gatewayId: "local", artifactId: reportId }, "r4", comment)
    expect(asked).toEqual([undefined])
  })
})

describe("an artifact's newest version through the gateway adapter", () => {
  const record = (version: number, commentId?: string): ConversationArtifact => ({
    artifactId: reportId,
    version,
    name: "plan.md",
    digest,
    mediaType: "text/markdown",
    size: 10,
    source: { kind: "lease", lease: "l1" },
    actor: { kind: "agent", person: "p", surface: "s", turnId: "e1" },
    recordedAtMs: version,
    ...(commentId ? { commentId } : {}),
  })
  const reading = (versions: ConversationArtifact[]) =>
    over({
      "artifacts.listVersions": () => ({
        artifactId: reportId,
        items: versions,
        revision: 7,
        named: false,
        more: false,
      }),
    }).source
  const key = artifactIn(chatId, reportId)

  it("[ARTIFACT-018] reads the newest version and every version made for a thread", async () => {
    const answer = await reading([
      record(1),
      record(2, "c".repeat(32)),
      record(3),
    ]).newest(key)
    expect(answer.version.version).toBe(3)
    expect(answer.version.commentId).toBeUndefined()
    expect(answer.edits).toEqual([{ commentId: "c".repeat(32), version: 2 }])
    expect(answer.change).toBe(7)
  })

  it("[ARTIFACT-024|test|reads-every-page] reads every page of the versions, and shows the last one of the last page", async () => {
    const every = [record(1, "c".repeat(32)), record(2), record(3), record(4), record(5)]
    const { source } = over({
      "artifacts.listVersions": ({ after = 0 }) => ({
        artifactId: reportId,
        items: every.slice(after, after + 2),
        revision: 7 + after,
        named: after > 0,
        more: after + 2 < every.length,
      }),
    })
    const answer = await source.newest(key)
    expect(answer.version.version).toBe(5)
    expect(answer.edits).toEqual([{ commentId: "c".repeat(32), version: 1 }])
    expect(answer.change).toBe(11)
    expect(answer.named).toBe(true)
  })

  it("[PLUGIN-010] reads an app's version as the person with the app beside them", async () => {
    const answer = await reading([
      {
        ...record(1),
        source: { kind: "plugin", plugin: "student-workspace" },
        actor: { kind: "person", person: "p", surface: "s" },
      },
    ]).newest(key)
    expect(answer.version.author).toEqual({
      kind: "person",
      person: "p",
      app: "student-workspace",
    })
    const agent = await reading([record(1)]).newest(key)
    expect(agent.version.author.app).toBeUndefined()
  })

  it.each(["session_not_found", "session_deleted", "artifact_not_found"])(
    "[LIBTAB-010|unit|an-artifact-gone-with-its-chat] reads %s as an artifact that is not there",
    async (code) => {
      const { source } = over({ "artifacts.listVersions": refuses(code) })
      await expect(source.newest(key)).rejects.toMatchObject({ refusal: "not-found" })
    },
  )

  it("[APPRIGHT-009|test|named-with-its-person] reads an app's comment and reply as the person with the app beside them", async () => {
    const author = {
      kind: "person",
      person: "p",
      surface: "app:notes",
      plugin: "notes",
    } as const
    const written = { author, text: "Say more.", createdAtMs: 1 }
    const { source } = over({
      "artifacts.listComments": () => ({
        artifactId: reportId,
        items: [
          {
            commentId: threadId,
            artifactId: reportId,
            version: 1,
            outdated: false,
            replies: [{ replyId: "e".repeat(32), ...written }],
            replyCount: 1,
            resolved: false,
            ...written,
          },
        ],
        revision: 1,
      }),
    })
    const { comments } = await source.comments(key)
    const shown = { kind: "person", person: "p", app: "notes" }
    expect(comments[0]?.author).toEqual(shown)
    expect(comments[0]?.replies[0]?.author).toEqual(shown)
  })

  it("[ARTIFACT-018] keeps the thread on the newest version when it was made for one", async () => {
    const answer = await reading([record(1, "c".repeat(32))]).newest(key)
    expect(answer.version.commentId).toBe("c".repeat(32))
  })

  it.each(["capabilities_refused", "attachment_not_found", "request_reused"] as const)(
    "reports %s from addVersion as refused instead of lost",
    async (code) => {
      const { source } = over({
        "attachments.beginUpload": (params) => ({
          requestId: params.requestId,
          state: "stored",
          ticket: null,
          expiresAtMs: null,
          digest: params.digest,
          mediaType: params.mediaType,
          size: params.size,
        }),
        "artifacts.addVersion": refuses(code),
      })
      const answer = await source.revise(key, {
        requestId: "req-1",
        baseVersion: 1,
        mimeType: "text/markdown",
        text: "updated",
        replace: false,
      })
      expect(answer).toEqual({ kind: "refused", refusal: "unavailable" })
    },
  )

  it("saves an empty document revision as a single newline so server 1-byte validation accepts it", async () => {
    const uploaded: { readonly size: number; readonly text: string }[] = []
    const { calls, asked } = answeringClient({
      "attachments.beginUpload": (params) => ({
        requestId: params.requestId,
        state: "upload_required",
        ticket: "a".repeat(64),
        expiresAtMs: 60_000,
        digest: null,
        mediaType: null,
        size: null,
      }),
      "artifacts.addVersion": (params) => ({
        requestId: params.requestId,
        artifactId: reportId,
        version: 2,
        revision: 9,
      }),
    })
    const source = artifactsGateway(
      async () => ({
        ...calls,
        files: {
          upload: async ({ ticket, mediaType, bytes }) => {
            expect(ticket).toBe("a".repeat(64))
            uploaded.push({ size: bytes.size, text: await bytes.text() })
            const sent = asked[0]?.params as { digest: string }
            return {
              digest: sent.digest,
              mediaType,
              size: bytes.size,
            }
          },
        },
      }),
      async () => {},
    )
    const answer = await source.revise(key, {
      requestId: "req-empty",
      baseVersion: 1,
      mimeType: "text/markdown",
      text: "",
      replace: false,
    })
    expect(answer).toEqual({ kind: "committed", version: 2, change: 9 })
    expect(uploaded).toEqual([{ size: 1, text: "\n" }])
    expect(asked[0]?.params).toMatchObject({ size: 1 })
    expect(asked[1]?.params).toMatchObject({ upload: { size: 1 } })
  })

  it("roundtrips paired startRelpos and endRelpos on addComment and listComments", async () => {
    const anchor = {
      quote: "beta",
      prefix: "Alpha ",
      suffix: " gamma",
      startRelpos: "AQID",
      endRelpos: "BAUG",
    }
    const { source, asked } = over({
      "artifacts.addComment": (params) => ({
        requestId: params.requestId,
        comment: {
          commentId: threadId,
          artifactId: reportId,
          version: params.version,
          ...(params.anchor ? { anchor: params.anchor } : {}),
          outdated: false,
          author: { kind: "person", person: "p", surface: "s" },
          text: params.text,
          createdAtMs: 1,
          replies: [],
          replyCount: 0,
          resolved: false,
        },
        revision: 3,
      }),
      "artifacts.listComments": () => ({
        artifactId: reportId,
        items: [
          {
            commentId: threadId,
            artifactId: reportId,
            version: 1,
            anchor,
            outdated: false,
            author: { kind: "person", person: "p", surface: "s" },
            text: "Check wording",
            createdAtMs: 1,
            replies: [],
            replyCount: 0,
            resolved: false,
          },
        ],
        revision: 3,
      }),
    })

    const added = await source.comment(key, "req-relpos", {
      version: 1,
      anchor,
      text: "Check wording",
    })
    expect(added).toEqual({ commentId: threadId, change: 3 })
    expect(asked()[0]).toMatchObject({ anchor })

    const listed = await source.comments(key)
    expect(listed.comments[0]?.anchor).toEqual(anchor)
  })
})
