import { expect, it } from "vitest"
import { providerChanges, providerPatch } from "./provider-patch"

const adapt = (patch: string) => providerPatch({ path: "notes.md", patch })

it("admits the path and patch together before the viewer can parse either", () => {
  const patch = "@@ -1 +1 @@\n-original\n+new\n"
  expect(adapt(patch)).toEqual({
    path: "notes.md",
    oldText: "original\n",
    newText: "new\n",
    additions: 1,
    deletions: 1,
  })
  for (const path of [
    "x\n@@ -1 +1 @@\n-a\n+b\n",
    "x\rname",
    "x\u2028name",
    "x\u2029name",
    "x\tname",
    "dir/",
  ]) {
    expect(providerPatch({ path, patch })).toBeUndefined()
  }
})

it("keeps context, indentation, and literal markup on their own sides", () => {
  expect(adapt("@@ -1,3 +1,3 @@\n start\n-  old\n+<button>\n \n")).toEqual({
    path: "notes.md",
    oldText: "start\n  old\n\n",
    newText: "start\n<button>\n\n",
    additions: 1,
    deletions: 1,
  })
  expect(adapt("@@ -0,0 +1 @@\n++data")?.newText).toBe("+data\n")
  expect(adapt("@@ -1 +0,0 @@\n--data")?.oldText).toBe("-data\n")
})

it("leaves partial, ambiguous, or malformed patches intact for the code block", () => {
  for (const raw of [
    "@@ -9 +9 @@\n-a\n+b",
    "@@ -1 +1 @@\n-a\n+b\n@@ -5 +5 @@\n-c\n+d",
    "@@ -1,9 +1 @@\n-a\n+b",
    "@@ -1 +1 @@\n-a\n+a",
    "@@ -1 +1 @@\n-a\n+b\n\\ No newline at end of file",
    "unstructured",
  ])
    expect(adapt(raw)).toBeUndefined()
})

it("keeps ambiguous positions and redundant changes in the original patch", () => {
  for (const patch of [
    "@@ -1,3 +1,3 @@\n-a\n-b\n-c\n+a\n+b\n+d\n",
    "@@ -1,3 +1,3 @@\n-a\n a\n b\n+c",
    "@@ -1,3 +1,3 @@\n a\n-a\n b\n+c",
    "@@ -1,2 +1,3 @@\n a\n+a\n b",
  ])
    expect(adapt(patch)).toBeUndefined()
})

it("bounds synchronous re-diff work without truncating a patch", () => {
  const rows = (count: number) => `@@ -0,0 +1,${count} @@\n${"+added\n".repeat(count)}`
  expect(adapt(rows(500))?.additions).toBe(500)
  expect(adapt(rows(501))).toBeUndefined()
  expect(adapt(rows(500) + "\n+one more")).toBeUndefined()
})

it("keeps same-path text separate and excludes literal fallbacks from review progress", () => {
  const file = {
    originNumber: 1,
    uploaded: true,
    path: "docs/check.md",
    patch: "@@ -1 +1 @@\n-a\n+b",
  }
  const { files, texts, totals, entries } = providerChanges([
    file,
    { ...file, uploaded: false, patch: "@@ -1 +1 @@\n-a\n+c" },
    { ...file, path: "../unsafe" },
    { ...file, path: "empty", patch: "" },
  ])
  expect(files.map((f) => f.path)).toEqual([
    "Snapshot 1/docs/check.md",
    "Repository 1/docs/check.md",
  ])
  expect([...texts.values()].map((t) => t.newText)).toEqual(["b\n", "c\n"])
  expect(totals).toEqual({ files: 2, additions: 2, deletions: 2 })
  expect(entries.slice(2).map((e) => e.file.path)).toEqual(["../unsafe", "empty"])
})

it("distinguishes repeated file names within an origin without qualifying unique single-origin paths", () => {
  const file = {
    originNumber: 1,
    uploaded: true,
    path: "notes.md",
    patch: "@@ -1 +1 @@\n-a\n+b",
  }
  expect(providerChanges([file]).files[0]?.path).toBe(file.path)
  expect(providerChanges([file, file]).texts.size).toBe(2)
})

it("keeps files that become directories distinct in either order", () => {
  const file = {
    originNumber: 1,
    uploaded: true,
    path: "config",
    patch: "@@ -1 +1 @@\n-a\n+b",
  }
  const nested = { ...file, path: "config/file" }
  for (const paths of [
    [file, nested],
    [nested, file],
  ]) {
    const listing = providerChanges(paths)
    expect(listing.files.map((f) => f.path)).toEqual(
      paths.map((f, i) => "File " + (i + 1) + "/" + f.path),
    )
  }
})
