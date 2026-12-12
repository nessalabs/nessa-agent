import { NessaRpcError, type ArtifactLibraryParams } from "@nessa/client"
import { describe, expect, it } from "vitest"
import { LibraryRefused, type LibraryAsk } from "../../model/artifact-library"
import { artifactsGateway, type ArtifactsClient } from "./artifacts-gateway"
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
    attachments: {},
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
})
