import { describe, expect, it } from "vitest"
import { createChangesApi } from "./changes-api.js"

const version = "a".repeat(64)
const conversationId = "11111111-2222-4333-8444-555555555555"
const ready = {
  state: "ready",
  version,
  root: "/repo",
  repository: {
    name: "repo",
    branch: "work",
    baseRef: "main",
    baseCommit: "b".repeat(40),
  },
  files: [
    {
      path: "a.txt",
      oldPath: null,
      status: "modified",
      additions: 1,
      deletions: 1,
      binary: false,
      newBlob: "c".repeat(40),
      oldBlob: "d".repeat(40),
      largeStamp: null,
    },
  ],
  offset: 0,
  next: 1,
  totals: { files: 2, additions: 2, deletions: 1 },
  truncated: false,
}

function recording(reply: unknown) {
  const asked: unknown[] = []
  const api = createChangesApi({
    request: async (method: string, params: unknown) => {
      asked.push([method, params])
      return reply
    },
  } as never)
  return { api, asked }
}

const fileParams = {
  conversationId,
  version,
  path: "a.txt",
  side: "new" as const,
  oldBlob: null,
  newBlob: "c".repeat(40),
  offset: 0,
  maxBytes: 32768,
}
const guideRead = (answer: unknown) => recording(answer).api.guideRead({ conversationId })

describe("changes", () => {
  it("reads a page and sends each method its own params", async () => {
    const { api, asked } = recording(ready)
    expect(await api.read({ conversationId })).toEqual(ready)
    await api.read({ conversationId, page: { version, offset: 1 } })
    expect(asked).toEqual([
      ["changes.read", { conversationId }],
      ["changes.read", { conversationId, page: { version, offset: 1 } }],
    ])
  })

  it("reads one range of one side", async () => {
    const answer = { state: "ready", size: 3, offset: 0, data: "YWJj" }
    const { api, asked } = recording(answer)
    const params = {
      conversationId,
      version,
      path: "a.txt",
      side: "new" as const,
      oldBlob: null,
      newBlob: "c".repeat(40),
      offset: 0,
      maxBytes: 32768,
    }
    expect(await api.file(params)).toEqual(answer)
    expect(asked).toEqual([["changes.file", params]])
  })

  it("reads and sets a guide", async () => {
    const { api } = recording({ root: "/repo", version })
    expect(await api.guideSet({ conversationId, version, guide: {} as never })).toEqual({
      root: "/repo",
      version,
    })
    expect(await guideRead({})).toEqual({})
    expect(await guideRead({ root: "/repo" })).toEqual({ root: "/repo" })
  })

  it("refuses answers off their schema", async () => {
    for (const bad of [
      { state: "ready" },
      { ...ready, version: "short" },
      { ...ready, next: 0 },
      { ...ready, files: [{ ...ready.files[0], status: "copied" }] },
      { state: "moved", files: [] },
      { state: "gone" },
    ])
      await expect(recording(bad).api.read({ conversationId })).rejects.toThrow(TypeError)
    for (const bad of [
      { state: "ready", size: 3, offset: 0 },
      { state: "tooLarge" },
      { state: "changed", data: "" },
      { state: "other" },
    ])
      await expect(recording(bad).api.file(fileParams)).rejects.toThrow(TypeError)
    for (const bad of [{ guide: {} }, { root: "/r", version }, { root: 1 }])
      await expect(guideRead(bad)).rejects.toThrow(TypeError)
  })

  it("reads a whole guide and refuses one off the ChangeGuide shape", async () => {
    const sequence = {
      actors: [
        { id: "a", label: "App" },
        { id: "g", label: "Gateway", mark: "new" },
      ],
      steps: [{ from: "a", to: "g", label: "read", reply: false }],
    }
    const guide = {
      overview: {
        title: "Read changes",
        summary: "What changed.",
        points: ["one", "two", "three"],
        flow: { before: sequence, after: sequence },
      },
      parts: [
        {
          title: "Part",
          body: "Why.",
          files: [{ path: "a.txt", lines: { start: 1, end: 2 } }],
        },
      ],
      smaller: { summary: "Rest.", groups: [], rest: { label: "Other files" } },
    }
    const kept = { root: "/repo", version, guide }
    expect(await guideRead(kept)).toEqual(kept)
    const unchanged = {
      ...guide,
      overview: { ...guide.overview, flow: { unchanged: "No flow." } },
    }
    expect(await guideRead({ ...kept, guide: unchanged })).toEqual({
      ...kept,
      guide: unchanged,
    })
    for (const broken of [
      { overview: {}, parts: [null] },
      { ...guide, parts: [null] },
      { ...guide, overview: { ...guide.overview, title: 1 } },
      { ...guide, overview: { ...guide.overview, flow: { before: sequence } } },
      {
        ...guide,
        overview: { ...guide.overview, flow: { unchanged: "x", after: sequence } },
      },
      {
        ...guide,
        parts: [
          { title: "P", body: "B", files: [{ path: "a", lines: { start: 0, end: 1 } }] },
        ],
      },
      { ...guide, parts: [{ title: "P", body: "B", files: [], extra: 1 }] },
      { ...guide, smaller: { summary: "Rest.", groups: [] } },
      {
        ...guide,
        overview: {
          ...guide.overview,
          flow: {
            before: { ...sequence, actors: [{ id: "a", label: "A", mark: "x" }] },
            after: sequence,
          },
        },
      },
    ])
      await expect(guideRead({ ...kept, guide: broken })).rejects.toThrow(TypeError)
  })
})
