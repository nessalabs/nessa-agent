import { describe, expect, it } from "vitest"
import {
  artifactBlocks,
  mergeArtifact,
  mergeConflicts,
  mergedText,
  settleConflict,
} from "./artifact-merge"

const doc = (...blocks: string[]) => blocks.join("\n\n") + "\n"

describe("artifact blocks", () => {
  it("joins back to the same bytes", () => {
    for (const text of [
      "",
      "a",
      "a\n\nb",
      "a\n\n\n\nb\n",
      "\n\na\n",
      "# T\n\n- x\n- y\n\ntail",
    ])
      expect(artifactBlocks(text).join("")).toBe(text)
  })
})

describe("three-way merge by block", () => {
  const base = doc("# Plan", "one", "two", "three")

  it("takes the agent's block where the person did not touch it", () => {
    const mine = doc("# Plan", "ONE", "two", "three")
    const theirs = doc("# Plan", "one", "two", "THREE")
    const merge = mergeArtifact(base, mine, theirs, [])
    expect(mergeConflicts(merge)).toBe(0)
    expect(mergedText(merge)).toBe(doc("# Plan", "ONE", "two", "THREE"))
  })

  it("keeps the person's deletion and the agent's deletion", () => {
    const mine = doc("# Plan", "two", "three")
    const theirs = doc("# Plan", "one", "two")
    expect(mergedText(mergeArtifact(base, mine, theirs, []))).toBe(doc("# Plan", "two"))
  })

  it("keeps a Keep mine while the agent leaves that block alone, even after the person edits it again", () => {
    const first = mergeArtifact(doc("x", "y"), doc("y"), doc("o1", "y"), [])
    const settled = settleConflict(
      first,
      first.chunks.findIndex((chunk) => chunk.kind === "conflict"),
      "mine",
    )
    expect(settled.kept).toHaveLength(1)
    const typedAgain = doc("t2", "y")
    const later = mergeArtifact(doc("o1", "y"), typedAgain, doc("o1", "o2"), settled.kept)
    expect(mergeConflicts(later)).toBe(0)
    expect(mergedText(later)).toBe(doc("t2", "o2"))
    expect(later.kept).toEqual(settled.kept)
    const deleted = mergeArtifact(doc("o1", "y"), doc("y"), doc("o1", "o2"), settled.kept)
    expect(mergedText(deleted)).toBe(doc("o2"))
    expect(deleted.kept).toEqual(settled.kept)
    const changedAgain = mergeArtifact(
      doc("o1", "y"),
      doc("y"),
      doc("o3", "y"),
      settled.kept,
    )
    expect(mergeConflicts(changedAgain)).toBe(1)
    expect(changedAgain.kept).toEqual([])
  })

  it("shows a block both sides changed differently as a conflict holding the person's text", () => {
    const mine = doc("# Plan", "mine", "two", "three")
    const theirs = doc("# Plan", "theirs", "two", "three")
    const merge = mergeArtifact(base, mine, theirs, [])
    expect(mergeConflicts(merge)).toBe(1)
    expect(mergedText(merge)).toBe(mine)
    const index = merge.chunks.findIndex((chunk) => chunk.kind === "conflict")
    expect(mergedText(settleConflict(merge, index, "theirs"))).toBe(theirs)
    const kept = settleConflict(merge, index, "mine")
    expect(mergedText(kept)).toBe(mine)
    expect(kept.kept).toEqual([{ mine: "mine", theirs: "theirs" }])
  })

  it("a deletion against a change is a conflict", () => {
    const mine = doc("# Plan", "two", "three")
    const theirs = doc("# Plan", "ONE", "two", "three")
    expect(mergeConflicts(mergeArtifact(base, mine, theirs, []))).toBe(1)
  })

  it("a kept block stays kept until the agent changes it again", () => {
    const kept = [{ mine: "mine", theirs: "theirs" }]
    const draft = doc("# Plan", "mine", "two", "three")
    const newestAfterKeep = doc("# Plan", "theirs", "two", "three")
    const untouched = mergeArtifact(
      newestAfterKeep,
      draft,
      doc("# Plan", "theirs", "two", "THREE"),
      kept,
    )
    expect(mergeConflicts(untouched)).toBe(0)
    expect(untouched.kept).toEqual(kept)
    const changedAgain = mergeArtifact(
      newestAfterKeep,
      draft,
      doc("# Plan", "again", "two", "three"),
      kept,
    )
    expect(mergeConflicts(changedAgain)).toBe(1)
    expect(changedAgain.kept).toEqual([])
  })

  it("never loses a block either side changed alone, over random edits", () => {
    const words = ["a", "b", "c", "d", "e"]
    let seed = 7
    const random = (n: number) => {
      seed = (seed * 1103515245 + 12345) % 2147483648
      return seed % n
    }
    for (let round = 0; round < 400; round += 1) {
      const baseBlocks = words.slice(0, 2 + random(4))
      const edit = (blocks: string[], tag: string) =>
        blocks.flatMap((block) => {
          const roll = random(5)
          if (roll === 0) return []
          if (roll === 1) return [`${block}${tag}`]
          return [block]
        })
      const mineBlocks = edit(baseBlocks, "m")
      const theirsBlocks = edit(baseBlocks, "t")
      const merge = mergeArtifact(
        doc(...baseBlocks),
        doc(...mineBlocks),
        doc(...theirsBlocks),
        [],
      )
      const text = mergedText(merge)
      for (const block of mineBlocks)
        if (!baseBlocks.includes(block)) expect(text).toContain(block)
      const conflicted = merge.chunks.some((chunk) => chunk.kind === "conflict")
      if (!conflicted)
        for (const block of theirsBlocks)
          if (!baseBlocks.includes(block)) expect(text).toContain(block)
    }
  })
})
