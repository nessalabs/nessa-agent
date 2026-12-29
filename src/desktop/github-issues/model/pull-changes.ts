import type { ChangedFile, ChangeTotals } from "../../workspace/model/changes"

export interface PullFile {
  readonly path: string
  readonly previousPath?: string
  readonly status: "added" | "modified" | "deleted" | "renamed"
  readonly additions: number
  readonly deletions: number
  readonly patch?: string
  readonly patchTruncated: boolean
  readonly mark: string
}

export interface PullLines {
  readonly additions: number
  readonly deletions: number
}

export interface PullFiles {
  readonly head: string
  readonly base: string
  readonly files: readonly PullFile[]
  readonly lines: PullLines
  readonly complete: boolean
}

export type PullFileText =
  | { readonly state: "patch"; readonly patch: string; readonly cut?: string }
  | { readonly state: "absent"; readonly message: string }

export const pullFileWords = {
  tooLarge: "GitHub doesn’t send changes this large. Read this file on GitHub.",
  noLines:
    "No changed lines to show. The file is binary or empty, or only its name or mode changed.",
  cut: "The rest is too long to show here. Read it on GitHub.",
} as const

export function pullFileText(file: PullFile): PullFileText {
  if (file.patch || file.patchTruncated) {
    return {
      state: "patch",
      patch: file.patch ?? "",
      ...(file.patchTruncated ? { cut: pullFileWords.cut } : {}),
    }
  }
  const lines = file.additions + file.deletions
  return {
    state: "absent",
    message: lines > 0 ? pullFileWords.tooLarge : pullFileWords.noLines,
  }
}

export function changedFile(file: PullFile): ChangedFile {
  return {
    path: file.path,
    oldPath: file.previousPath ?? null,
    status: file.status,
    additions: file.additions,
    deletions: file.deletions,
    binary: false,
    oldBlob: null,
    newBlob: file.mark,
    largeStamp: null,
  }
}

export function pullTotals({ files, lines }: PullFiles): ChangeTotals {
  return { files: files.length, ...lines }
}

export interface PullRead<File> {
  readonly head: string
  readonly files: readonly File[]
  readonly sure: boolean
}

export type PullPart<File> =
  | { readonly state: "more"; readonly read: PullRead<File>; readonly after: number }
  | { readonly state: "end"; readonly read: PullRead<File> }
  | { readonly state: "moved" }

export function joinPullPart<File extends { readonly path: string }>(
  read: PullRead<File>,
  part: {
    readonly items: readonly File[]
    readonly head?: string
    readonly next?: number
  },
): PullPart<File> {
  if (part.head !== undefined && part.head !== read.head) return { state: "moved" }
  const seen = new Set(read.files.map((file) => file.path))
  const joined = {
    head: read.head,
    files: [...read.files, ...part.items.filter((file) => !seen.has(file.path))],
    sure: read.sure && part.head !== undefined,
  }
  return part.next === undefined
    ? { state: "end", read: joined }
    : { state: "more", read: joined, after: part.next }
}

export function holdsEveryLine(files: readonly PullFile[], told: PullLines): boolean {
  let additions = 0
  let deletions = 0
  for (const file of files) {
    additions += file.additions
    deletions += file.deletions
  }
  return additions === told.additions && deletions === told.deletions
}
