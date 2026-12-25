import { describe, expect, it } from "vitest"
import { artifactRefKey, type ArtifactRef } from "../../model/artifact-ref"
import type { CopiesChange } from "../../model/copies"
import { partContract, refusalFrom } from "../../testing/part-contract"
import { standInWorld, testNow } from "../../testing/stand-in-world"
import { inMemoryCopies, type CopiesSeed, type CopySeed } from "./in-memory-copies"

const ref = (artifactId: string): ArtifactRef => ({ gatewayId: "local", artifactId })
const seedOf = (index: number, state?: CopySeed["state"]): CopySeed => ({
  artifact: ref(`artifact-${index}`),
  row: {
    computerId: "local",
    name: `note-${index}.md`,
    kind: "document",
    mimeType: "text/markdown",
    version: 1,
    copiedAt: testNow - index,
  },
  text: `# Note ${index}`,
  ...(state ? { state } : {}),
})
const key = { isOpen: () => true, follow: () => () => {} }
const copyKey = (index: number) => ({
  computerId: "local",
  artifactId: `artifact-${index}`,
  version: 1,
})
const seed = (more: Partial<CopiesSeed> = {}): CopiesSeed => ({
  keeping: true,
  computers: [{ computerId: "local", name: "This Mac", here: true, awake: true }],
  artifacts: [seedOf(0), seedOf(1, "only_here"), seedOf(2, "waiting")],
  ...more,
})

partContract<CopiesChange>("the copies stand-in", () => {
  const world = standInWorld()
  const part = inMemoryCopies(seed(), key, world.ports)
  return {
    ...world,
    part,
    read: part.standing,
    change: { kind: "keep_one", artifact: ref("artifact-1"), on: true },
    other: { kind: "keep_one", artifact: ref("artifact-0"), on: false },
    changeElsewhere: () => part.change("elsewhere-1", { kind: "keep_all", on: false }),
  }
})

describe("the copies stand-in", () => {
  it("[CLOUDUI-009|test|copy-states] says each artifact's state, and off for all when off", async () => {
    const copies = inMemoryCopies(seed(), key, standInWorld().ports)
    const refs = [0, 1, 2, 9].map((index) => ref(`artifact-${index}`))
    const states = async () => {
      const found = await copies.statesOf(refs)
      return refs.map((each) => found.get(artifactRefKey(each)))
    }
    expect(await states()).toEqual(["copied", "only_here", "waiting", "only_here"])
    expect(await copies.standing()).toMatchObject({
      state: "copying",
      waiting: 1,
      copied: 1,
      onlyHere: 1,
    })
    await copies.change("press-0", {
      kind: "keep_one",
      artifact: ref("artifact-9"),
      on: true,
    })
    expect(await states()).toEqual(["copied", "only_here", "waiting", "copied"])
    await copies.change("press-1", { kind: "keep_all", on: false })
    expect(await states()).toEqual(["off", "off", "off", "off"])
    expect(await copies.standing()).toMatchObject({ state: "off", copied: 0 })
  })

  it("[CLOUDUI-009|test|every-page] lists every copy across its pages", async () => {
    const artifacts = Array.from({ length: 120 }, (_, index) => seedOf(index))
    const copies = inMemoryCopies(seed({ artifacts }), key, standInWorld().ports)
    const names: string[] = []
    let next: string | undefined
    do {
      const page = await copies.rows("local", next)
      names.push(...page.rows.map((row) => row.name))
      next = page.next
    } while (next !== undefined)
    expect(names).toEqual(artifacts.map((each) => each.row.name))
  })

  it("[CLOUDUI-009|test|locked-copies] opens a copy only where the key is", async () => {
    const open = inMemoryCopies(seed(), key, standInWorld().ports)
    const { bytes, row } = await open.open(copyKey(0))
    expect(new TextDecoder().decode(bytes)).toBe("# Note 0")
    expect(row.size).toBe(bytes.byteLength)
    expect(await refusalFrom(open.open(copyKey(1)))).toEqual({ kind: "gone" })
    const locked = inMemoryCopies(
      seed(),
      { ...key, isOpen: () => false },
      standInWorld().ports,
    )
    expect(await refusalFrom(locked.open(copyKey(0)))).toEqual({ kind: "locked" })
    const other = open.open({ ...copyKey(0), version: 2 })
    expect(await refusalFrom(other)).toEqual({ kind: "gone" })
  })
})
