import { artifactIn } from "../../model/artifacts"
import { expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import { createQuestionFlights } from "../../application/question-flights"
import type { PublishedOutputs, RememberedPins } from "../../application/ports"
import type { OutputPin } from "../../model/output-pins"
import { fakeSource, keptFilter, roomyGrid, settle, type FakeSource } from "../../testing"
import {
  deleteOutput,
  followWorkspace,
  loadWorkspace,
  openSession,
  openView,
  pinOutput,
  refreshOutputs,
} from "./commands"

const file = {
  kind: "file" as const,
  artifactId: "ab".repeat(16),
  version: 1,
  name: "report.html",
  digest: "sha256:" + "a".repeat(64),
  mediaType: "text/html",
  size: 12,
}

function keptPins(initial: readonly OutputPin[] = []) {
  const writes: (readonly OutputPin[])[] = []
  const kept: RememberedPins & { writes: typeof writes } = {
    writes,
    read: () => initial,
    write: (pins) => void writes.push(pins),
  }
  return kept
}

async function shown({
  outputs,
  outputPins = keptPins(),
}: { outputs?: PublishedOutputs; outputPins?: RememberedPins } = {}) {
  const fake = fakeSource()
  let next = 0
  const store = makeDesktopStore({
    workspace: fake,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    outputs,
    outputPins,
  })
  await store.dispatch(loadWorkspace())
  await settle()
  store.dispatch(followWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  await settle()
  return { store, fake }
}

function publish(fake: FakeSource, published: (typeof file)[], total = published.length) {
  const current = fake.transcripts.get("a")
  if (!current) throw new Error("no transcript")
  const next = {
    ...current,
    published,
    publishedTotal: total,
    revision: current.revision + 1,
  }
  fake.transcripts.set("a", next)
  fake.emit({ kind: "transcript", transcript: next })
}

const reads = (fake: FakeSource) =>
  fake.calls.filter(([method, id]) => method === "transcript" && id === "a").length

it("reads the session's outputs again on Refresh, whatever read is on its way", async () => {
  const { store, fake } = await shown()
  const before = reads(fake)
  fake.hold("transcript")
  store.dispatch(refreshOutputs({ sessionId: "a" }))
  store.dispatch(refreshOutputs({ sessionId: "a" }))
  await fake.release("transcript")
  await settle()
  expect(reads(fake)).toBe(before + 2)
  store.dispatch(refreshOutputs({ sessionId: "nobody" }))
  await settle()
  expect(
    fake.calls.some(([method, id]) => method === "transcript" && id === "nobody"),
  ).toBe(false)
})

it("deletes through the window's outputs and reads the view again, answered or not", async () => {
  const remove = vi
    .fn<PublishedOutputs["delete"]>()
    .mockResolvedValueOnce(undefined)
    .mockRejectedValueOnce(new Error("attachment_cleanup_unavailable"))
  const { store, fake } = await shown({ outputs: { delete: remove } })
  expect(store.getState().workspace.outputsDeletable).toBe(true)
  const before = reads(fake)
  await store.dispatch(deleteOutput(artifactIn("a", file.artifactId)))
  await settle()
  expect(remove).toHaveBeenLastCalledWith(artifactIn("a", file.artifactId))
  expect(reads(fake)).toBe(before + 1)
  await expect(
    store.dispatch(deleteOutput(artifactIn("a", file.artifactId))),
  ).rejects.toThrow()
  await settle()
  expect(reads(fake)).toBe(before + 2)
})

it("offers no Delete where the window cannot delete", async () => {
  const { store } = await shown()
  expect(store.getState().workspace.outputsDeletable).toBe(false)
  await expect(
    store.dispatch(deleteOutput(artifactIn("a", file.artifactId))),
  ).rejects.toThrow()
})

it("keeps pins between launches and lets one go only when the view says its file is gone", async () => {
  const outputPins = keptPins()
  const { store, fake } = await shown({ outputPins })
  publish(fake, [file])
  await settle()
  store.dispatch(pinOutput({ sessionId: "a", file }))
  await settle()
  expect(outputPins.writes.at(-1)).toHaveLength(1)
  publish(fake, [], 3)
  await settle()
  expect(store.getState().workspace.outputPins).toHaveLength(1)
  publish(fake, [])
  await settle()
  expect(store.getState().workspace.outputPins).toEqual([])
  expect(outputPins.writes.at(-1)).toEqual([])
})

it("reads pins kept from the last launch into the first state", async () => {
  const pin: OutputPin = {
    sessionId: "a",
    artifactId: file.artifactId,
    name: file.name,
    mimeType: file.mediaType,
    size: file.size,
  }
  const { store } = await shown({ outputPins: keptPins([pin]) })
  expect(store.getState().workspace.outputPins).toEqual([pin])
})

it("CHATMOVE-009: keeps a pin with its file when the chat moves, and still opens it", async () => {
  const { store, fake } = await shown()
  publish(fake, [file])
  store.dispatch(pinOutput({ sessionId: "a", file }))
  await settle()
  const pins = store.getState().workspace.outputPins
  const there = "box-1:a"
  const kept = fake.transcripts.get("a")!
  fake.transcripts.set(there, {
    ...kept,
    sessionId: there,
    published: [],
    publishedTotal: 0,
  })
  fake.emit({
    kind: "chat-places",
    places: [
      { sessionId: "a", work: "there", boxId: "box-1", trouble: null, told: null },
    ],
    listedAs: { a: there },
  })
  await settle()
  expect(store.getState().workspace.transcripts[there]?.published).toEqual([])
  expect(store.getState().workspace.outputPins).toBe(pins)
  store.dispatch(openView({ kind: "outputs", sessionId: "a", file: file.artifactId }))
  await settle()
  expect(store.getState().workspace.transcripts.a?.published).toEqual([file])
  expect(store.getState().workspace.outputPins).toBe(pins)
})
