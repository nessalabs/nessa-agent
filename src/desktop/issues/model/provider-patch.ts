const MAX_DIFF_ROWS = 500

export function providerPatch({ path, patch }: { path: string; patch?: string }) {
  if (
    !patch ||
    !path.slice(path.lastIndexOf("/") + 1).trim() ||
    /[\p{Cc}\p{Zl}\p{Zp}]/u.test(path)
  )
    return
  const rows = patch.split("\n", MAX_DIFF_ROWS + 3)
  if (rows.at(-1) === "") rows.pop()
  if (rows.length > MAX_DIFF_ROWS + 1) return
  const header = /^@@ -(0|1)(?:,(\d+))? \+(0|1)(?:,(\d+))? @@$/.exec(rows[0] ?? "")
  if (!header) return
  const before = Number(header[2] ?? 1)
  const after = Number(header[4] ?? 1)
  if ((header[1] === "0") !== (before === 0) || (header[3] === "0") !== (after === 0))
    return
  const oldLines: string[] = []
  const newLines: string[] = []
  const added = new Set<string>()
  const removed = new Set<string>()
  let additions = 0
  let deletions = 0
  for (const row of rows.slice(1)) {
    const mark = row[0]
    if (mark !== " " && mark !== "+" && mark !== "-") return
    const text = row.slice(1)
    if (mark !== "+") oldLines.push(text)
    if (mark !== "-") newLines.push(text)
    if (mark === "+") {
      additions++
      added.add(text)
    }
    if (mark === "-") {
      deletions++
      removed.add(text)
    }
  }
  if (before !== oldLines.length || after !== newLines.length) return
  if (
    oldLines.some((line) => added.has(line)) ||
    newLines.some((line) => removed.has(line))
  )
    return
  const text = (lines: string[]) => (lines.length ? lines.join("\n") + "\n" : "")
  const oldText = text(oldLines)
  const newText = text(newLines)
  if (oldText === newText) return
  return { path, oldText, newText, additions, deletions }
}

interface FileInput {
  path: string
  uploaded: boolean
  originNumber: number
  patch?: string
}

function origin(file: FileInput) {
  return (file.uploaded ? "Snapshot " : "Repository ") + file.originNumber
}

export function providerChanges<T extends FileInput>(
  input: readonly T[],
  review: readonly FileInput[] = input,
) {
  const multi = new Set(review.map(origin)).size > 1
  const names = input.map((file) => (multi ? origin(file) + "/" : "") + file.path)
  const repeated =
    new Set(names).size !== names.length ||
    names.some((name) => names.some((other) => other.startsWith(name + "/")))
  const entries = input.map((file, i) => {
    const path = (repeated ? "File " + (i + 1) + "/" : "") + names[i]
    const diff = file.path
      .split("/")
      .every((part) => part.trim() && part !== "." && part !== "..")
      ? providerPatch(file)
      : undefined
    return { file, path, diff }
  })
  const texts = new Map<string, { state: "ready"; oldText: string; newText: string }>()
  const totals = { files: 0, additions: 0, deletions: 0 }
  const files = entries.flatMap(({ path, diff }) => {
    if (!diff) return []
    const { additions, deletions, oldText, newText } = diff
    texts.set(path, { state: "ready", oldText, newText })
    totals.files++
    totals.additions += additions
    totals.deletions += deletions
    return [
      {
        path,
        additions,
        deletions,
        status: "modified" as const,
        binary: false,
        oldPath: null,
        newBlob: null,
        oldBlob: null,
      },
    ]
  })
  return { files, texts, totals, entries }
}
