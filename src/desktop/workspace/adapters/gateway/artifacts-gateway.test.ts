import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { LibraryRefused, type LibraryAsk } from "../../model/artifact-library"
import { artifactIn } from "../../model/artifacts"
import type { ClientGroups } from "@nessa/client/internal"
import { artifactsGateway } from "./artifacts-gateway"
import { gatewayChannel } from "./gateway-views"

const chatId = "00000000-0000-4000-8000-000000000001"
const reportId = "a".repeat(32)
const threadId = "b".repeat(32)
const digest = `sha256:${"d".repeat(64)}`

const row = {
  conversationId: chatId,
  artifactId: reportId,
  name: "report.md",
  mimeType: "text/markdown",
  kind: "document",
  size: 10,
  version: 1,
  digest,
  recordedAt: 1,
  publisher: "agent",
  reach: "own",
  change: 1,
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

const library = (answer: NonNullable<Answers["artifact.library"]>) =>
  over({ "artifact.library": answer })

const first: LibraryAsk = { sort: "newest", limit: 60 }

describe("library through the gateway adapter", () => {
  it("[LIBRARY-021] names the default project by the gateway's id and gives rows the index's", async () => {
    const { source, asked } = library(() => ({
      rows: [row, { ...row, artifactId: "2".repeat(32), channelId: "ch_abcdefghij" }],
      whole: true,
    }))
    const page = await source.library("local", { ...first, channelId: gatewayChannel.id })
    expect(asked()[0]).toMatchObject({ channelId: "default" })
    expect(page.rows.map((each) => each.channelId)).toEqual([
      gatewayChannel.id,
      "ch_abcdefghij",
    ])
  })

  it("[LIBRARY-021] passes a project channel through unchanged", async () => {
    const { source, asked } = library(() => ({ rows: [], whole: true }))
    await source.library("local", { ...first, channelId: "ch_abcdefghij" })
    await source.library("local", first)
    expect(asked()).toEqual([{ ...first, channelId: "ch_abcdefghij" }, first])
  })

  it("[PLUGIN-010|unit|library-filters-by-app] asks for an app's artifacts and keeps each row's app and the apps that exist", async () => {
    const { source, asked } = library(() =>
      Promise.resolve({
        rows: [{ ...row, publisher: "person", app: "student-workspace" }, row],
        whole: true,
        apps: ["notes", "student-workspace"],
      }),
    )
    const page = await source.library("local", { ...first, app: "student-workspace" })
    expect(asked()[0]).toMatchObject({ app: "student-workspace" })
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

  it("[LIBRARY-024] reads method_unavailable from a shared store as unavailable", async () => {
    const { source } = library(refuses("method_unavailable"))
    await expect(source.library("local", first)).rejects.toMatchObject({
      refusal: "unavailable",
    })
  })

  it("[LIBRARY-025|unit|a-recent-row-without-its-key-fails-the-page] takes a recent page with a row missing recentAt as failed", async () => {
    const { source } = library((params) => ({
      rows: [params.sort === "recent" ? row : { ...row, recentAt: 5 }],
      whole: true,
    }))
    await expect(
      source.library("local", { ...first, sort: "recent" }),
    ).rejects.toMatchObject({ refusal: "failed" })
    await expect(source.library("local", first)).resolves.toMatchObject({ whole: true })
  })

  it("[LIBRARY-025|unit|the-focus-view-marks-each-artifact-it-shows] tells the artifact's gateway and swallows a refusal", async () => {
    const { source, asked } = over({ "artifact.opened": refuses("forbidden") })
    await expect(source.opened(artifactIn(chatId, reportId))).resolves.toBeUndefined()
    expect(asked()).toEqual([{ conversationId: chatId, artifactId: reportId }])
  })

  it("[ARTSTORE-011|unit|the-window-reads-without-a-chat-that-is-gone] asks again without the chat only when the chat is what is missing", async () => {
    const asked: unknown[] = []
    const failing = (code: string, alone: () => ArtifactCommentResult) =>
      over({
        "artifact.comment": (params) => {
          asked.push(params.conversationId)
          return params.conversationId === undefined ? alone() : refuses(code)()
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
        createdAt: 1,
        replies: [],
        replyCount: 0,
        resolved: false,
      },
      change: 4,
    }
    const kept = failing("conversation_deleted", () => written)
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
    const unsure = failing("conversation_deleted", refuses("rate_limited"))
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
    mimeType: "text/markdown",
    size: 10,
    source: { kind: "lease", lease: "l1" },
    actor: { kind: "agent", person: "p", surface: "s", executionId: "e1" },
    recordedAt: version,
    ...(commentId ? { commentId } : {}),
  })
  const reading = (versions: ConversationArtifact[]) =>
    over({
      "artifact.versions": () => ({
        artifactId: reportId,
        versions,
        change: 7,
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
      "artifact.versions": ({ after = 0 }) => ({
        artifactId: reportId,
        versions: every.slice(after, after + 2),
        change: 7 + after,
        more: after + 2 < every.length,
      }),
    })
    const answer = await source.newest(key)
    expect(answer.version.version).toBe(5)
    expect(answer.edits).toEqual([{ commentId: "c".repeat(32), version: 1 }])
    expect(answer.change).toBe(11)
  })

  it("[PLUGIN-010] reads an app's version as the person with the app beside them", async () => {
    const answer = await reading([
      {
        ...record(1),
        source: { kind: "app", app: "student-workspace" },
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

  it.each(["conversation_not_found", "conversation_deleted", "artifact_not_found"])(
    "[LIBTAB-010|unit|an-artifact-gone-with-its-chat] reads %s as an artifact that is not there",
    async (code) => {
      const { source } = over({ "artifact.versions": refuses(code) })
      await expect(source.newest(key)).rejects.toMatchObject({ refusal: "not-found" })
    },
  )

  it("[APPRIGHT-009|test|named-with-its-person] reads an app's comment and reply as the person with the app beside them", async () => {
    const author = {
      kind: "person",
      person: "p",
      surface: "app:notes",
      app: "notes",
    } as const
    const written = { author, text: "Say more.", createdAt: 1 }
    const { source } = over({
      "artifact.comments": () => ({
        artifactId: reportId,
        comments: [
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
        change: 1,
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
})
