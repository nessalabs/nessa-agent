import { chatsStay } from "../../model/chat-place"
import type { ChangesReadFileParams, ChangesListParams } from "@nessa/client/internal"
import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import { expect, it } from "vitest"
import type { ChangedFile } from "../../model/changes"
import { qualifyEntityId } from "../../model/gateway-id"
import { changesGateway, rangeBytes } from "./changes-gateway"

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
    oldBlob: "1".repeat(40),
    newBlob: "2".repeat(40),
    largeStamp: null,
  }
}

const ready = (files: ChangedFile[], offset: number, next?: number) => ({
  state: "ready" as const,
  version,
  root: "/repo",
  repository: {
    name: "repo",
    github: null,
    branch: "main",
    baseRef: "main",
    baseCommit: "c".repeat(40),
  },
  items: files,
  offset,
  ...(next === undefined ? {} : { next }),
  totals: { files: 3, additions: 3, deletions: 3 },
  truncated: false,
})

function fake(overrides: Answers = {}) {
  const gateways: string[] = []
  const { calls, asked } = answeringClient({
    "changes.list": ({ page }) =>
      page ? ready([row("c")], 2) : ready([row("a"), row("b")], 0, 2),
    "changes.readFile": () => ({ state: "ready", size: 0, offset: 0, data: "" }),
    "changes.getGuide": () => ({}),
    ...overrides,
  })
  const source = changesGateway(async (gatewayId) => {
    gateways.push(gatewayId)
    return calls
  }, chatsStay)
  const sent = <Params>(method: string) =>
    asked.filter((each) => each.method === method).map((each) => each.params as Params)
  return {
    source,
    reads: () => sent<ChangesListParams>("changes.list"),
    files: () => sent<ChangesReadFileParams>("changes.readFile"),
    gateways,
  }
}

it("reads every page of a listing into one, by the conversation's own id and gateway", async () => {
  const { source, reads, gateways } = fake()
  const answer = await source.read(qualifyEntityId("box", conversationId), null)
  expect(gateways).toEqual(["box"])
  expect(reads()).toEqual([
    { sessionId: conversationId },
    { sessionId: conversationId, page: { version, offset: 2 } },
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
    "changes.list": (params) => {
      return params.page ? { state: "moved" } : ready([row("a")], 0, 1)
    },
  })
  expect(await source.read(conversationId, null)).toEqual({ state: "moved" })
})

it("a glance reads the first page alone and keeps no files", async () => {
  const { source, reads, gateways } = fake()
  const answer = await source.glance({ gatewayId: "box", rawId: conversationId })
  expect(gateways).toEqual(["box"])
  expect(reads()).toEqual([{ sessionId: conversationId }])
  expect(answer).toEqual({
    state: "ready",
    repository: ready([], 0).repository,
    totals: { files: 3, additions: 3, deletions: 3 },
    truncated: false,
  })
})

it("passes a listing that is not ready through", async () => {
  const { source } = fake({ "changes.list": () => ({ state: "notRepository" }) })
  expect(await source.read(conversationId, null)).toEqual({ state: "notRepository" })
})

it("reads a side range by range and joins the bytes before decoding them", async () => {
  const text = `a${"é".repeat(rangeBytes)}`
  const bytes = new TextEncoder().encode(text)
  const { source, files } = fake({
    "changes.readFile": (params) => {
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
  expect(files().map((each) => each.offset)).toEqual([0, rangeBytes, 2 * rangeBytes])
  expect(files()[0]).toMatchObject({
    sessionId: conversationId,
    version,
    path: "a",
    side: "new",
    oldBlob: "1".repeat(40),
    newBlob: "2".repeat(40),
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
    "changes.readFile": () => ({
      state: "ready",
      size: 2,
      offset: 0,
      data: btoa("\xff\xfe"),
    }),
  })
  expect(await source.file(conversationId, version, row("a"), "new")).toEqual({
    state: "binary",
  })
})

it("passes changed, moved, missing and too large through", async () => {
  for (const state of ["changed", "moved", "missing", "binary"] as const) {
    const { source } = fake({ "changes.readFile": () => ({ state }) })
    expect(await source.file(conversationId, version, row("a"), "old")).toEqual({ state })
  }
  const { source } = fake({
    "changes.readFile": () => ({ state: "tooLarge", limit: 524288 }),
  })
  expect(await source.file(conversationId, version, row("a"), "new")).toEqual({
    state: "tooLarge",
    limit: 524288,
  })
})

it("refuses a range that does not move the side on", async () => {
  const { source } = fake({
    "changes.readFile": () => ({ state: "ready", size: 4, offset: 0, data: "" }),
  })
  await expect(source.file(conversationId, version, row("a"), "new")).rejects.toThrow(
    "Invalid changes.readFile answer",
  )
})

it("keeps the guide's root even when no guide is written, and none outside a repository", async () => {
  const guide = {
    overview: {
      title: "t",
      summary: "s",
      points: ["a", "b", "c"],
      flow: { unchanged: "same" },
    },
    parts: [],
  }
  expect(
    await fake({
      "changes.getGuide": () => ({ root: "/repo", guide, version }),
    }).source.guide(conversationId),
  ).toEqual({ root: "/repo", guide, version })
  expect(
    await fake({ "changes.getGuide": () => ({ root: "/repo" }) }).source.guide(
      conversationId,
    ),
  ).toEqual({ root: "/repo", guide: null, version: null })
  expect(await fake().source.guide(conversationId)).toBeNull()
})

it("says plainly when git is too old where the folder is", async () => {
  const { source } = fake({
    "changes.list": () => {
      throw refusing("changes_git_unavailable")
    },
  })
  await expect(source.read(conversationId, null)).rejects.toThrow("Git 2.44 or newer")
})

it("says what git said, which comes beside the code", async () => {
  const said = "fatal: bad object HEAD"
  const { source } = fake({
    "changes.list": () => {
      throw refusing("changes_git_failed", { details: { message: said } })
    },
  })
  await expect(source.read(conversationId, null)).rejects.toThrow(said)
})

it("[TURNCARD-004|test|named-on-its-gateway] reads one turn on every page and names the other chat as this window knows it", async () => {
  const otherId = "0b9cf6cb-8f5d-4bb8-8a3e-2f1f0a6d7c11"
  const others = { files: 2, items: [{ path: "b", sessionId: otherId }, { path: "c" }] }
  const { source, reads } = fake({
    "changes.list": ({ page }) =>
      page ? ready([row("c")], 2) : { ...ready([row("a"), row("b")], 0, 2), others },
  })
  const answer = await source.read(qualifyEntityId("box", conversationId), "turn")
  expect(reads()).toEqual([
    { sessionId: conversationId, turnId: "turn" },
    { sessionId: conversationId, turnId: "turn", page: { version, offset: 2 } },
  ])
  expect(answer.state === "ready" && answer.others).toEqual({
    files: 2,
    items: [{ path: "b", sessionId: qualifyEntityId("box", otherId) }, { path: "c" }],
  })
})

it("reads a turn that was not kept apart from one that changed nothing", async () => {
  const changed = { files: 0, additions: 0, deletions: 0 }
  const { source } = fake({
    "changes.listTurns": () => ({
      items: [
        { turnId: "one", state: "kept", changed, others: 1, truncated: false },
        { turnId: "two", state: "notKept" },
      ],
      earlier: false,
      keeping: true,
    }),
  })
  expect(await source.turns(conversationId)).toEqual({
    turns: [
      { turnId: "one", changed, others: 1, isWhole: true },
      { turnId: "two", changed: null, others: 0, isWhole: true },
    ],
    isKeeping: true,
  })
})
