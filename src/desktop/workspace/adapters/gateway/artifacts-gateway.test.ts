import { NessaRpcError, type ArtifactLibraryParams } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { LibraryRefused, type LibraryAsk } from "../../model/artifact-library"
import { artifactIn } from "../../model/artifacts"
import {
  artifactsGateway,
  asArtifactsClient,
  type ArtifactsClient,
} from "./artifacts-gateway"
import { gatewayChannel } from "./gateway-views"

const row = {
  conversationId: "c1",
  artifactId: "a1",
  name: "report.md",
  mimeType: "text/markdown",
  kind: "document",
  size: 10,
  version: 1,
  digest: "d",
  recordedAt: 1,
  publisher: "agent",
  reach: "own",
} as const

function gatewayAnswering(answer: (params: ArtifactLibraryParams) => Promise<unknown>) {
  const asked: ArtifactLibraryParams[] = []
  const client = {
    artifacts: {
      library: (params: ArtifactLibraryParams) => {
        asked.push(params)
        return answer(params)
      },
    },
    calls: {},
    files: {},
  } as unknown as ArtifactsClient
  const source = artifactsGateway(
    () => Promise.resolve(client),
    () => Promise.resolve(),
  )
  return { source, asked }
}

const first: LibraryAsk = { sort: "newest", limit: 60 }

describe("library through the gateway adapter", () => {
  it("[LIBRARY-021] names the default project by the gateway's id and gives rows the index's", async () => {
    const { source, asked } = gatewayAnswering(() =>
      Promise.resolve({
        rows: [row, { ...row, artifactId: "a2", channelId: "ch_abcdefghij" }],
        whole: true,
      }),
    )
    const page = await source.library("local", { ...first, channelId: gatewayChannel.id })
    expect(asked[0]?.channelId).toBe("default")
    expect(page.rows.map((each) => each.channelId)).toEqual([
      gatewayChannel.id,
      "ch_abcdefghij",
    ])
  })

  it("[LIBRARY-021] passes a project channel through unchanged", async () => {
    const { source, asked } = gatewayAnswering(() =>
      Promise.resolve({ rows: [], whole: true }),
    )
    await source.library("local", { ...first, channelId: "ch_abcdefghij" })
    await source.library("local", first)
    expect(asked.map((each) => each.channelId)).toEqual(["ch_abcdefghij", undefined])
  })

  it("[PLUGIN-010|unit|library-filters-by-app] asks for an app's artifacts and keeps each row's app and the apps that exist", async () => {
    const { source, asked } = gatewayAnswering(() =>
      Promise.resolve({
        rows: [{ ...row, publisher: "person", app: "student-workspace" }, row],
        whole: true,
        apps: ["notes", "student-workspace"],
      }),
    )
    const page = await source.library("local", { ...first, app: "student-workspace" })
    expect(asked[0]?.app).toBe("student-workspace")
    expect(page.rows.map((each) => each.app)).toEqual(["student-workspace", undefined])
    expect(page.apps).toEqual(["notes", "student-workspace"])
  })

  it("[LIBRARY-024] reads invalid_request as a stale cursor only when a cursor was sent", async () => {
    const { source } = gatewayAnswering(() =>
      Promise.reject(new NessaRpcError("invalid_request", "bad")),
    )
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
    const { source } = gatewayAnswering(() =>
      Promise.reject(new NessaRpcError("method_unavailable", "shared")),
    )
    await expect(source.library("local", first)).rejects.toMatchObject({
      refusal: "unavailable",
    })
  })

  it("[LIBRARY-025|unit|a-recent-row-without-its-key-fails-the-page] takes a recent page with a row missing recentAt as failed", async () => {
    const { source } = gatewayAnswering((params) =>
      Promise.resolve({
        rows: [params.sort === "recent" ? row : { ...row, recentAt: 5 }],
        whole: true,
      }),
    )
    await expect(
      source.library("local", { ...first, sort: "recent" }),
    ).rejects.toMatchObject({ refusal: "failed" })
    await expect(source.library("local", first)).resolves.toMatchObject({ whole: true })
  })

  it("[LIBRARY-025|unit|the-focus-view-marks-each-artifact-it-shows] tells the artifact's gateway and swallows a refusal", async () => {
    const asked: unknown[] = []
    const client = {
      artifacts: {
        opened: (params: unknown) => {
          asked.push(params)
          return Promise.reject(new NessaRpcError("forbidden", "no"))
        },
      },
      calls: {},
      files: {},
    } as unknown as ArtifactsClient
    const source = artifactsGateway(
      () => Promise.resolve(client),
      () => Promise.resolve(),
    )
    await expect(source.opened(artifactIn("c1", "a1"))).resolves.toBeUndefined()
    expect(asked).toEqual([{ conversationId: "c1", artifactId: "a1" }])
  })

  it("[ARTSTORE-011|unit|the-window-reads-without-a-chat-that-is-gone] asks again without the chat only when the chat is what is missing", async () => {
    const asked: unknown[] = []
    const refusing = (code: string, alone: () => Promise<unknown>) =>
      artifactsGateway(
        () =>
          Promise.resolve({
            artifacts: {
              comment: (params: { conversationId?: string }) => {
                asked.push(params.conversationId)
                return params.conversationId === undefined
                  ? alone()
                  : Promise.reject(new NessaRpcError(code, "no"))
              },
            },
            calls: {},
            files: {},
          } as unknown as ArtifactsClient),
        () => Promise.resolve(),
      )
    const comment = { version: 1, text: "Shorter" }
    const written = {
      comment: {
        commentId: "m1",
        version: 1,
        author: { kind: "person", person: "p" },
        replies: [],
      },
      change: 4,
    }
    const kept = refusing("conversation_deleted", () => Promise.resolve(written))
    expect(await kept.comment(artifactIn("c1", "a1"), "r1", comment)).toEqual({
      commentId: "m1",
      change: 4,
    })
    expect(asked.splice(0)).toEqual(["c1", undefined])
    const busy = refusing("rate_limited", () => Promise.resolve(written))
    expect(await busy.comment(artifactIn("c1", "a1"), "r2", comment)).toEqual({
      refused: "rate-limited",
    })
    expect(asked.splice(0)).toEqual(["c1"])
    const gone = refusing("artifact_not_found", () =>
      Promise.reject(new NessaRpcError("invalid_request", "guests may not")),
    )
    expect(await gone.comment(artifactIn("c1", "a1"), "r3", comment)).toEqual({
      refused: "not-found",
    })
    const unsure = refusing("conversation_deleted", () =>
      Promise.reject(new NessaRpcError("rate_limited", "later")),
    )
    expect(await unsure.comment(artifactIn("c1", "a1"), "r5", comment)).toEqual({
      refused: "rate-limited",
    })
    asked.splice(0)
    await kept.comment({ gatewayId: "local", artifactId: "a1" }, "r4", comment)
    expect(asked).toEqual([undefined])
  })
})

describe("an artifact's newest version through the gateway adapter", () => {
  const record = (version: number, commentId?: string) => ({
    artifactId: "a1",
    version,
    name: "plan.md",
    digest: `d${version}`,
    mimeType: "text/markdown",
    size: 10,
    source: { kind: "lease", lease: "l1" },
    actor: { kind: "agent", person: "p", executionId: "e1" },
    recordedAt: version,
    ...(commentId ? { commentId } : {}),
  })
  const reading = (versions: unknown[]) =>
    artifactsGateway(
      () =>
        Promise.resolve({
          artifacts: {
            versions: () => Promise.resolve({ artifactId: "a1", versions, change: 7 }),
          },
          calls: {},
          files: {},
        } as unknown as ArtifactsClient),
      () => Promise.resolve(),
    )
  const key = artifactIn("c1", "a1")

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
      const source = artifactsGateway(
        () =>
          Promise.resolve({
            artifacts: { versions: () => Promise.reject(new NessaRpcError(code, "no")) },
            calls: {},
            files: {},
          } as unknown as ArtifactsClient),
        () => Promise.resolve(),
      )
      await expect(source.newest(key)).rejects.toMatchObject({ refusal: "not-found" })
    },
  )

  it("[APPRIGHT-009|test|named-with-its-person] reads an app's comment and reply as the person with the app beside them", async () => {
    const author = { kind: "person", person: "p", surface: "app:notes", app: "notes" }
    const written = { author, text: "Say more.", createdAt: 1 }
    const source = artifactsGateway(
      () =>
        Promise.resolve({
          artifacts: {
            comments: () =>
              Promise.resolve({
                artifactId: "a1",
                comments: [
                  {
                    commentId: "c1",
                    artifactId: "a1",
                    version: 1,
                    outdated: false,
                    replies: [{ replyId: "r1", ...written }],
                    replyCount: 1,
                    resolved: false,
                    ...written,
                  },
                ],
                change: 1,
              }),
          },
          calls: {},
          files: {},
        } as unknown as ArtifactsClient),
      () => Promise.resolve(),
    )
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

it.each(["artifacts", "calls", "files"])(
  "refuses a gateway whose client has no %s as unavailable",
  (missing) => {
    const whole = { artifacts: {}, calls: {}, files: {} }
    expect(asArtifactsClient(whole)).toBe(whole)
    expect(() => asArtifactsClient({ ...whole, [missing]: undefined })).toThrow(
      expect.objectContaining({ refusal: "unavailable" }),
    )
  },
)
