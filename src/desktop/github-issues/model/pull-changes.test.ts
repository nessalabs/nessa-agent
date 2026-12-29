import { describe, expect, it } from "vitest"
import { reviewMark } from "../../workspace/model/changes"
import {
  changedFile,
  holdsEveryLine,
  joinPullPart,
  pullFileText,
  pullFileWords,
  pullTotals,
  type PullFile,
} from "./pull-changes"

const file = (path: string, over: Partial<PullFile> = {}): PullFile => ({
  path,
  status: "modified",
  additions: 2,
  deletions: 1,
  patch: "@@ -1 +1 @@\n-a\n+b",
  patchTruncated: false,
  mark: `mark-${path}`,
  ...over,
})

describe("what a changed file shows", () => {
  it("draws its lines, and says when the end is missing", () => {
    expect(pullFileText(file("a"))).toEqual({
      state: "patch",
      patch: "@@ -1 +1 @@\n-a\n+b",
    })
    expect(pullFileText(file("a", { patchTruncated: true }))).toMatchObject({
      state: "patch",
      cut: pullFileWords.cut,
    })
    expect(
      pullFileText(file("a", { patch: undefined, patchTruncated: true })),
    ).toMatchObject({ state: "patch", cut: pullFileWords.cut })
  })

  it("tells a file GitHub held back from one with no changed lines", () => {
    expect(pullFileText(file("a", { patch: undefined }))).toEqual({
      state: "absent",
      message: pullFileWords.tooLarge,
    })
    expect(
      pullFileText(file("a", { patch: undefined, additions: 0, deletions: 0 })),
    ).toEqual({ state: "absent", message: pullFileWords.noLines })
  })
})

describe("a changed file in the review", () => {
  it("keeps where it came from, and is a new file to review once its change differs", () => {
    const moved = changedFile(file("b", { status: "renamed", previousPath: "a" }))
    expect(moved).toMatchObject({ path: "b", oldPath: "a", status: "renamed" })
    const mark = (each: PullFile) => reviewMark("github", "o/r#1", changedFile(each))
    expect(mark(file("a"))).toBe(mark(file("a")))
    expect(mark(file("a"))).not.toBe(mark(file("a", { mark: "other" })))
  })

  it("tells the lines of the whole pull request while its files still arrive", () => {
    const lines = { additions: 400, deletions: 9 }
    expect(
      pullTotals({ head: "h", base: "main", files: [file("a")], lines, complete: false }),
    ).toEqual({
      files: 1,
      ...lines,
    })
  })
})

describe("joining the parts of a pull request", () => {
  const paths = (files: readonly { path: string }[]) => files.map((each) => each.path)
  const read = { head: "h", files: [file("a")], sure: true }

  it("goes on after the last part, without telling a file twice", () => {
    const part = joinPullPart(read, {
      items: [file("a"), file("b")],
      head: "h",
      next: 9,
    })
    if (part.state !== "more") throw new Error(part.state)
    expect(paths(part.read.files)).toEqual(["a", "b"])
    expect(part.after).toBe(9)
    expect(part.read.sure).toBe(true)
  })

  it("never joins files of two commits", () => {
    expect(joinPullPart(read, { items: [], head: "i" })).toEqual({ state: "moved" })
  })

  it("stays unsure once a part named no commit", () => {
    const part = joinPullPart(read, { items: [], next: 1 })
    if (part.state !== "more") throw new Error(part.state)
    expect(part.read.sure).toBe(false)
    expect(joinPullPart(part.read, { items: [], head: "h" })).toMatchObject({
      state: "end",
      read: { sure: false },
    })
  })

  it("is whole when its files hold every line the pull request tells", () => {
    expect(holdsEveryLine([file("a")], { additions: 2, deletions: 1 })).toBe(true)
    expect(holdsEveryLine([file("a")], { additions: 3, deletions: 1 })).toBe(false)
    expect(holdsEveryLine([file("a")], { additions: 2, deletions: 2 })).toBe(false)
  })
})
