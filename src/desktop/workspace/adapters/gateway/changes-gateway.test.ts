import {
  NessaRpcError,
  type ChangesFileParams,
  type ChangesReadParams,
} from "@nessa/client/internal"
import { expect, it } from "vitest"
import type { ChangedFile } from "../../model/changes"
import { qualifyEntityId } from "../../model/gateway-id"
import { changesGateway, rangeBytes, type ChangesClient } from "./changes-gateway"

const version = "a".repeat(64)
const conversationId = "6f1e7a52-4d0b-4c4e-9f62-6a3b1d2c9e01"

function row(path: string): ChangedFile {
  return {
    path,
    oldPath: null,
    status: "modified",
    additions: 1,
    deletions: 1,
    binary: false,
    oldBlob: `old-${path}`,
    newBlob: `new-${path}`,
    largeStamp: null,
  }
}

const ready = (files: ChangedFile[], offset: number, next?: number) => ({
  state: "ready" as const,
  version,
  root: "/repo",
  repository: { name: "repo", branch: "main", baseRef: "main", baseCommit: "c0" },
  files,
  offset,
  ...(next === undefined ? {} : { next }),
  totals: { files: 3, additions: 3, deletions: 3 },
  truncated: false,
})

function fake(overrides: Partial<ChangesClient["changes"]> = {}) {
  const reads: ChangesReadParams[] = []
  const files: ChangesFileParams[] = []
  const gateways: string[] = []
  const changes: ChangesClient["changes"] = {
    async read(params) {
      reads.push(params)
      if (!params.page) return ready([row("a"), row("b")], 0, 2)
      return ready([row("c")], 2)
    },
    async file(params) {
      files.push(params)
      return { state: "ready", size: 0, offset: 0, data: "" }
    },
    async guideRead() {
      return {}
    },
    ...overrides,
  }
  const source = changesGateway(async (gatewayId) => {
    gateways.push(gatewayId)
    return { changes }
  })
  return { source, reads, files, gateways }
}

it("reads every page of a listing into one, by the conversation's own id and gateway", async () => {
  const { source, reads, gateways } = fake()
  const answer = await source.read(qualifyEntityId("box", conversationId))
  expect(gateways).toEqual(["box"])
  expect(reads).toEqual([
    { conversationId },
    { conversationId, page: { version, offset: 2 } },
  ])
  expect(answer).toMatchObject({ state: "ready", version, root: "/repo" })
  expect(answer.state === "ready" && answer.files.map((file) => file.path)).toEqual([
    "a",
    "b",
    "c",
  ])
})

it("answers moved when a later page is no longer kept", async () => {
  const { source } = fake({
    async read(params) {
      return params.page ? { state: "moved" } : ready([row("a")], 0, 1)
    },
  })
  expect(await source.read(conversationId)).toEqual({ state: "moved" })
})

it("passes a listing that is not ready through", async () => {
  const { source } = fake({ read: async () => ({ state: "notRepository" }) })
  expect(await source.read(conversationId)).toEqual({ state: "notRepository" })
})

it("reads a side range by range and joins the bytes before decoding them", async () => {
  const text = `a${"é".repeat(rangeBytes)}`
  const bytes = new TextEncoder().encode(text)
  const files: ChangesFileParams[] = []
  const { source } = fake({
    async file(params) {
      files.push(params)
      const range = bytes.slice(params.offset, params.offset + params.maxBytes)
      return {
        state: "ready",
        size: bytes.length,
        offset: params.offset,
        data: btoa(String.fromCharCode(...range)),
      }
    },
  })
  const answer = await source.file(conversationId, version, row("a"), "new")
  expect(answer).toEqual({ state: "ready", text })
  expect(files.map((each) => each.offset)).toEqual([0, rangeBytes, 2 * rangeBytes])
  expect(files[0]).toMatchObject({
    conversationId,
    version,
    path: "a",
    side: "new",
    oldBlob: "old-a",
    newBlob: "new-a",
    maxBytes: rangeBytes,
  })
})

it("reads an empty side as empty text", async () => {
  const { source } = fake()
  expect(await source.file(conversationId, version, row("a"), "old")).toEqual({
    state: "ready",
    text: "",
  })
})

it("answers binary for bytes that are not UTF-8", async () => {
  const { source } = fake({
    file: async () => ({ state: "ready", size: 2, offset: 0, data: btoa("\xff\xfe") }),
  })
  expect(await source.file(conversationId, version, row("a"), "new")).toEqual({
    state: "binary",
  })
})

it("passes changed, moved, missing and too large through", async () => {
  for (const state of ["changed", "moved", "missing", "binary"] as const) {
    const { source } = fake({ file: async () => ({ state }) })
    expect(await source.file(conversationId, version, row("a"), "old")).toEqual({ state })
  }
  const { source } = fake({ file: async () => ({ state: "tooLarge", limit: 524288 }) })
  expect(await source.file(conversationId, version, row("a"), "new")).toEqual({
    state: "tooLarge",
    limit: 524288,
  })
})

it("refuses a range that does not move the side on", async () => {
  const { source } = fake({
    file: async () => ({ state: "ready", size: 4, offset: 0, data: "" }),
  })
  await expect(source.file(conversationId, version, row("a"), "new")).rejects.toThrow(
    "Invalid changes.file answer",
  )
})

it("keeps the guide's root even when no guide is written, and none outside a repository", async () => {
  const guide = {
    overview: { title: "t", summary: "s", points: [], flow: { unchanged: "same" } },
    parts: [],
  }
  expect(
    await fake({
      guideRead: async () => ({ root: "/repo", guide, version }),
    }).source.guide(conversationId),
  ).toEqual({ root: "/repo", guide, version })
  expect(
    await fake({ guideRead: async () => ({ root: "/repo" }) }).source.guide(
      conversationId,
    ),
  ).toEqual({ root: "/repo", guide: null, version: null })
  expect(await fake().source.guide(conversationId)).toBeNull()
})

it("says plainly when git is too old where the folder is", async () => {
  const { source } = fake({
    read: async () => {
      throw new NessaRpcError("changes_git_unavailable", "git 2.44 required")
    },
  })
  await expect(source.read(conversationId)).rejects.toThrow("Git 2.44 or newer")
})
