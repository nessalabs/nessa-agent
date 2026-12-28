import { artifactBounds } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { inMemoryArtifacts } from "../adapters/in-memory/in-memory-artifacts"
import type { StoredDraft } from "../model/artifact-draft"
import type { ArtifactKey } from "../model/artifacts"
import type { FilePart } from "../model/transcript"
import { artifactDraftInterval, createArtifactDrafts } from "./artifact-drafts"
import type { ArtifactDraftStore, ArtifactSource } from "./ports"

const key: ArtifactKey = {
  gatewayId: "local",
  sessionId: "s1",
  artifactId: "a".repeat(32),
}
const file: FilePart = {
  kind: "file",
  artifactId: key.artifactId,
  version: 1,
  name: "plan.md",
  digest: "sha256:v1",
  mediaType: "text/markdown",
  size: 1,
}
const v1 = "# Plan\n\none\n\ntwo\n"

function memoryStore(fail = { write: false }) {
  const drafts = new Map<string, StoredDraft>()
  const store: ArtifactDraftStore = {
    async read(at) {
      return drafts.get(at.artifactId)
    },
    async write(draft) {
      if (fail.write) throw new Error("disk full")
      drafts.set(draft.key.artifactId, draft)
    },
    async remove(at) {
      drafts.delete(at.artifactId)
    },
  }
  return { store, drafts, fail }
}

function world(options: { lose?: () => boolean; gate?: Promise<void> } = {}) {
  const gateway = inMemoryArtifacts({
    seeds: [{ sessionId: key.sessionId, file, text: v1, comments: [] }],
    now: () => 0,
    digestOf: (id, version) => `sha256:${id}-${version}`,
  })
  const sent: { requestId: string; text: string; replace: boolean }[] = []
  const source: ArtifactSource = {
    ...gateway,
    async revise(at, commit) {
      sent.push(commit)
      await options.gate
      const answer = await gateway.revise(at, commit)
      return options.lose?.() ? { kind: "lost" } : answer
    },
  }
  const timers: (() => void)[] = []
  let id = 0
  const disk = memoryStore()
  const drafts = createArtifactDrafts({
    store: disk.store,
    source,
    heldFiles: async (_sessionId, held) =>
      new Blob([gateway.bytes(held.digest) ?? ""], { type: held.mediaType }),
    newRequestId: () => `r${(id += 1)}`,
    after: (_ms, run) => {
      const fire = () => {
        timers.splice(timers.indexOf(fire), 1)
        run()
      }
      timers.push(fire)
      return () => {
        if (timers.includes(fire)) timers.splice(timers.indexOf(fire), 1)
      }
    },
  })
  const newestText = async () =>
    gateway.bytes((await gateway.newest(key)).version.digest) ?? ""
  return { gateway, drafts, sent, timers, disk, newestText }
}

const base = { version: 1, mimeType: "text/markdown", text: v1 }

describe("artifact drafts", () => {
  it("commits the person's text as the next version and clears the draft", async () => {
    const { drafts, newestText } = world()
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    expect(await drafts.commit(key, "done")).toEqual({ kind: "committed", version: 2 })
    expect(drafts.current(key)).toBeUndefined()
    expect(await newestText()).toBe("# Plan\n\nONE\n\ntwo\n")
  })

  it("commits nothing while the draft equals its base", async () => {
    const { drafts, sent } = world()
    drafts.edit(key, base, v1)
    expect(await drafts.commit(key, "close")).toEqual({ kind: "unchanged" })
    expect(sent).toEqual([])
  })

  it("keeps typing made while a commit is on its way, on the new version", async () => {
    let open = () => {}
    const { drafts, sent } = world({ gate: new Promise((resolve) => (open = resolve)) })
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    const running = drafts.commit(key, "done")
    while (sent.length === 0) await new Promise((resolve) => setTimeout(resolve, 0))
    drafts.edit(key, base, "# Plan\n\nONE\n\nTWO\n")
    open()
    await running
    expect(drafts.current(key)).toMatchObject({
      baseVersion: 2,
      text: "# Plan\n\nONE\n\nTWO\n",
      phase: "editing",
    })
  })

  it("merges onto the agent's version when stale, keeping the person's deletion", async () => {
    const { drafts, gateway, newestText } = world()
    drafts.edit(key, base, "# Plan\n\ntwo\n")
    gateway.publish(key, "# Plan\n\none\n\nTWO\n", "agent")
    expect(await drafts.commit(key, "done")).toEqual({ kind: "merged" })
    expect(drafts.current(key)).toMatchObject({ baseVersion: 2, text: "# Plan\n\nTWO\n" })
    expect(await drafts.commit(key, "done")).toEqual({ kind: "committed", version: 3 })
    expect(await newestText()).toBe("# Plan\n\nTWO\n")
  })

  it("shows a conflict and sends replace only after Keep mine", async () => {
    const { drafts, gateway, sent } = world()
    drafts.edit(key, base, "# Plan\n\nmine\n\ntwo\n")
    gateway.publish(key, "# Plan\n\ntheirs\n\ntwo\n", "agent")
    expect(await drafts.commit(key, "done")).toEqual({ kind: "conflict" })
    const draft = drafts.current(key)!
    expect(draft.phase).toBe("conflict")
    expect(draft.text).toBe("# Plan\n\nmine\n\ntwo\n")
    expect(await drafts.commit(key, "done")).toEqual({ kind: "conflict" })
    const index = draft.merge!.chunks.findIndex((chunk) => chunk.kind === "conflict")
    drafts.settle(key, index, "mine")
    expect(await drafts.commit(key, "done")).toEqual({ kind: "committed", version: 3 })
    expect(sent.at(-1)).toMatchObject({ replace: true, text: "# Plan\n\nmine\n\ntwo\n" })
  })

  it("Take theirs drops the person's block and sends no replace", async () => {
    const { drafts, gateway, sent } = world()
    drafts.edit(key, base, "# Plan\n\nmine\n\nTWO\n")
    gateway.publish(key, "# Plan\n\ntheirs\n\ntwo\n", "agent")
    await drafts.commit(key, "done")
    const index = drafts
      .current(key)!
      .merge!.chunks.findIndex((c) => c.kind === "conflict")
    drafts.settle(key, index, "theirs")
    await drafts.commit(key, "done")
    expect(sent.at(-1)).toMatchObject({
      replace: false,
      text: "# Plan\n\ntheirs\n\nTWO\n",
    })
  })

  it("retries a lost commit with the same request id only for the same bytes", async () => {
    let lose = true
    const { drafts, sent } = world({ lose: () => lose })
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    expect(await drafts.commit(key, "done")).toEqual({ kind: "unknown" })
    expect(drafts.current(key)?.phase).toBe("failed")
    lose = false
    expect(await drafts.commit(key, "done")).toEqual({ kind: "committed", version: 2 })
    expect(sent.map((commit) => commit.requestId)).toEqual(["r1", "r1"])
  })

  it("sends a new request id when the text changed after a lost commit", async () => {
    let lose = true
    const { drafts, sent } = world({ lose: () => lose })
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    await drafts.commit(key, "done")
    drafts.edit(key, base, "# Plan\n\nONE\n\nTWO\n")
    lose = false
    expect(await drafts.commit(key, "done")).toEqual({ kind: "merged" })
    expect(sent.map((commit) => commit.requestId)).toEqual(["r1", "r2"])
  })

  it("keeps the draft when the version cap refuses it", async () => {
    const { drafts, gateway } = world()
    for (let version = 2; version <= artifactBounds.versions; version += 1)
      gateway.publish(key, `# Plan\n\n${version}\n`, "agent")
    const at200 = {
      version: artifactBounds.versions,
      mimeType: "text/markdown",
      text: `# Plan\n\n${artifactBounds.versions}\n`,
    }
    drafts.edit(key, at200, "# Plan\n\nmine\n")
    expect(await drafts.commit(key, "done")).toEqual({
      kind: "refused",
      refusal: "version-cap",
    })
    expect(drafts.current(key)).toMatchObject({ phase: "cap", text: "# Plan\n\nmine\n" })
  })

  it("answers the cap again, never unchanged, when Done is pressed twice", async () => {
    const { drafts, gateway } = world()
    for (let version = 2; version <= artifactBounds.versions; version += 1)
      gateway.publish(key, `# Plan\n\n${version}\n`, "agent")
    const at200 = {
      version: artifactBounds.versions,
      mimeType: "text/markdown",
      text: `# Plan\n\n${artifactBounds.versions}\n`,
    }
    drafts.edit(key, at200, "# Plan\n\nmine\n")
    await drafts.commit(key, "done")
    expect(await drafts.commit(key, "done")).toEqual({
      kind: "refused",
      refusal: "version-cap",
    })
    expect(drafts.current(key)?.text).toBe("# Plan\n\nmine\n")
  })

  it("builds the next draft on the version it just committed, not the view's older one", async () => {
    const { drafts, sent } = world()
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    await drafts.commit(key, "done")
    drafts.edit(key, base, "# Plan\n\nONE\n\nTWO\n")
    expect(drafts.current(key)).toMatchObject({ baseVersion: 2 })
    expect(await drafts.commit(key, "done")).toEqual({ kind: "committed", version: 3 })
    expect(sent.at(-1)).toMatchObject({ baseVersion: 2, replace: false })
  })

  it("clears the unsaved mark once a later write of the same draft lands", async () => {
    const { drafts, disk } = world()
    let failures = 1
    const write = disk.store.write
    disk.store.write = async (draft) => {
      if (failures > 0) {
        failures -= 1
        throw new Error("disk full")
      }
      await write(draft)
    }
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    drafts.edit(key, base, "# Plan\n\nONE\n\nTWO\n")
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(drafts.current(key)?.unsaved).toBe(false)
  })

  it("commits again on Done when the text moved while a commit was on its way", async () => {
    let open = () => {}
    const { drafts, sent, newestText } = world({
      gate: new Promise((resolve) => (open = resolve)),
    })
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    const first = drafts.commit(key, "interval")
    while (sent.length === 0) await new Promise((resolve) => setTimeout(resolve, 0))
    drafts.edit(key, base, "# Plan\n\nONE\n\nTWO\n")
    const done = drafts.commit(key, "done")
    open()
    await first
    expect(await done).toEqual({ kind: "committed", version: 3 })
    expect(await newestText()).toBe("# Plan\n\nONE\n\nTWO\n")
  })

  it("says so when the autosave fails and keeps the draft in memory", async () => {
    const { drafts, disk } = world()
    disk.fail.write = true
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(drafts.current(key)).toMatchObject({
      unsaved: true,
      text: "# Plan\n\nONE\n\ntwo\n",
    })
    disk.fail.write = false
    drafts.edit(key, base, "# Plan\n\nONE\n\nTWO\n")
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(drafts.current(key)?.unsaved).toBe(false)
    expect(disk.drafts.get(key.artifactId)?.text).toBe("# Plan\n\nONE\n\nTWO\n")
  })

  it("commits every five minutes while the draft differs", async () => {
    const { drafts, timers, sent } = world()
    expect(artifactDraftInterval).toBe(300_000)
    drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    expect(timers).toHaveLength(1)
    timers[0]!()
    await new Promise((resolve) => setTimeout(resolve, 0))
    expect(sent).toHaveLength(1)
    expect(timers).toHaveLength(0)
  })

  it("restores a draft whose commit was on its way as failed, retried with its id", async () => {
    const first = world({ lose: () => true })
    first.drafts.edit(key, base, "# Plan\n\nONE\n\ntwo\n")
    await first.drafts.commit(key, "done")
    const stored = first.disk.drafts.get(key.artifactId)!
    const second = world()
    await second.disk.store.write(stored)
    second.drafts.follow(key, () => undefined)
    expect(await second.drafts.commit(key, "done")).toMatchObject({ kind: "committed" })
    expect(second.sent[0]?.requestId).toBe("r1")
  })

  it("never drops what the person typed, over random interleavings", async () => {
    let seed = 11
    const random = (n: number) => {
      seed = (seed * 1103515245 + 12345) % 2147483648
      return seed % n
    }
    for (let round = 0; round < 60; round += 1) {
      const { drafts, gateway, newestText } = world({ lose: () => random(4) === 0 })
      const typed: string[] = []
      for (let step = 0; step < 8; step += 1) {
        const roll = random(4)
        const draft = drafts.current(key)
        if (roll === 0 && draft?.phase !== "conflict") {
          const word = `p${round}x${step}`
          const current = draft ?? { text: await newestText(), baseVersion: 0 }
          const text = current.text.replace(/\n?$/, `\n\n${word}\n`)
          const at = draft
            ? {
                version: draft.baseVersion,
                mimeType: draft.mimeType,
                text: draft.baseText,
              }
            : {
                version: (await gateway.newest(key)).version.version,
                mimeType: "text/markdown",
                text: current.text,
              }
          drafts.edit(key, at, text)
          typed.push(word)
        } else if (roll === 1) {
          const newest = await newestText()
          gateway.publish(key, newest.replace("two", `two${step}`), "agent")
        } else if (roll === 2 && draft?.phase === "conflict") {
          const index = draft.merge!.chunks.findIndex(
            (chunk) => chunk.kind === "conflict" && !chunk.choice,
          )
          drafts.settle(key, index, "mine")
        } else await drafts.commit(key, "done")
        const now = drafts.current(key)?.text ?? ""
        const newest = await newestText()
        for (const word of typed)
          expect(now.includes(word) || newest.includes(word)).toBe(true)
      }
    }
  })

  it("keeps a reopened draft when an earlier discard removal is still pending", async () => {
    const { drafts, disk } = world()
    let finishRemove: (() => void) | undefined
    let markStarted: (() => void) | undefined
    const removeStarted = new Promise<void>((resolve) => {
      markStarted = resolve
    })
    const origRemove = disk.store.remove
    disk.store.remove = (target) =>
      new Promise<void>((resolve, reject) => {
        markStarted?.()
        finishRemove = () => {
          void origRemove(target).then(resolve, reject)
        }
      })

    const unsub1 = drafts.follow(key, () => undefined)
    drafts.edit(key, base, "# Plan\n\nFIRST\n\ntwo\n")
    const discarding = drafts.discard(key)
    await removeStarted
    unsub1()

    const unsub2 = drafts.follow(key, () => undefined)
    drafts.edit(key, base, "# Plan\n\nSECOND\n\ntwo\n")
    finishRemove?.()
    await discarding
    await Promise.resolve()

    expect(drafts.current(key)?.text).toBe("# Plan\n\nSECOND\n\ntwo\n")
    expect(drafts.loaded(key)).toBe(true)
    unsub2()
  })
})
