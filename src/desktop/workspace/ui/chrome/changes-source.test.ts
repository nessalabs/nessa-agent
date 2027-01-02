import { expect, it } from "vitest"
import type { ChangesSource } from "../../application/ports"
import { sideKey, type ChangedFile, type SideAnswer } from "../../model/changes"
import { qualifyEntityId } from "../../model/gateway-id"
import { ChangeReads, sideReadsAtOnce } from "./changes-source"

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

const paths = ["a.ts", "b.ts", "c.ts"]

function source() {
  const pending: { path: string; resolve: (answer: SideAnswer) => void }[] = []
  let most = 0
  const changes: ChangesSource = {
    glance: async () => ({ state: "notRepository" }),
    turns: async () => ({ turns: [], isKeeping: false }),
    async read() {
      return {
        state: "ready",
        version: "v1",
        root: "/repo",
        repository: {
          name: "repo",
          github: null,
          branch: "main",
          baseRef: "main",
          baseCommit: "c0",
        },
        files: paths.map(row),
        totals: { files: 3, additions: 3, deletions: 3 },
        truncated: false,
      }
    },
    file(_, __, file) {
      return new Promise((resolve) => {
        pending.push({ path: file.path, resolve })
        most = Math.max(most, pending.length)
      })
    },
    async guide() {
      return null
    },
  }
  return { changes, pending, most: () => most }
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

it("reads at most two sides at once per gateway and the rest as each answers", async () => {
  const { changes, pending, most } = source()
  const reads = new ChangeReads(changes)
  const at = {
    sessionId: qualifyEntityId("box", "6f1e7a52-4d0b-4c4e-9f62-6a3b1d2c9e01"),
    turnId: null,
  }
  reads.refresh(at)
  await settle()
  reads.need(at, paths)
  await settle()
  expect(pending).toHaveLength(sideReadsAtOnce)
  while (pending.length > 0) {
    pending.shift()?.resolve({ state: "ready", text: "x" })
    await settle()
  }
  expect(most()).toBe(sideReadsAtOnce)
  const texts = reads.get(at).texts
  for (const path of paths)
    for (const side of ["old", "new"] as const)
      expect(texts.get(sideKey(path, side))).toEqual({ state: "ready", text: "x" })
})

it("skips a queued side whose listing changed before its turn", async () => {
  const { changes, pending } = source()
  const reads = new ChangeReads(changes)
  const at = { sessionId: "6f1e7a52-4d0b-4c4e-9f62-6a3b1d2c9e01", turnId: null }
  reads.refresh(at)
  await settle()
  reads.need(at, paths)
  await settle()
  const original = changes.read
  changes.read = async (...of) => ({ ...(await original(...of)), version: "v2" })
  reads.refresh(at)
  await settle()
  expect(reads.get(at).texts.size).toBe(0)
  pending.splice(0).forEach((each) => each.resolve({ state: "ready", text: "x" }))
  await settle()
  expect(pending).toHaveLength(0)
})
