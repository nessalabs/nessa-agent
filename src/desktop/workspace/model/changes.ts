export type ChangedStatus = "added" | "modified" | "deleted" | "renamed" | "submodule"

export interface ChangedFile {
  readonly path: string
  readonly oldPath: string | null
  readonly status: ChangedStatus
  readonly additions: number
  readonly deletions: number
  readonly binary: boolean
  readonly newBlob: string | null
  readonly oldBlob: string | null
  readonly largeStamp: string | null
}

export interface ChangeRepository {
  readonly name: string
  readonly branch: string | null
  readonly baseRef: string | null
  readonly baseCommit: string | null
}

export interface ChangeTotals {
  readonly files: number
  readonly additions: number
  readonly deletions: number
}

export interface ReadyListing {
  readonly state: "ready"
  readonly version: string
  readonly root: string
  readonly repository: ChangeRepository
  readonly files: readonly ChangedFile[]
  readonly totals: ChangeTotals
  readonly truncated: boolean
}

export type ChangeListing =
  ReadyListing | { readonly state: "notRepository" | "elsewhere" | "folderMissing" }

export interface FileLines {
  readonly start: number
  readonly end: number
}

export interface FileRef {
  readonly path: string
  readonly lines?: FileLines
}

export interface SequenceActor {
  readonly id: string
  readonly label: string
  readonly mark?: "new" | "removed"
}

export interface SequenceStep {
  readonly from: string
  readonly to: string
  readonly label: string
  readonly reply?: boolean
}

export interface Sequence {
  readonly actors: SequenceActor[]
  readonly steps: SequenceStep[]
}

export interface ChangeGuide {
  readonly overview: {
    readonly title: string
    readonly summary: string
    readonly points: string[]
    readonly flow: {
      readonly before?: Sequence
      readonly after?: Sequence
      readonly unchanged?: string
    }
  }
  readonly parts: {
    readonly title: string
    readonly body: string
    readonly files: FileRef[]
  }[]
  readonly smaller?: {
    readonly summary: string
    readonly groups: { readonly label: string; readonly files: FileRef[] }[]
    readonly rest?: { readonly label: string }
  }
}

export interface GuideAnswer {
  readonly root: string
  readonly guide: ChangeGuide | null
  readonly version: string | null
}

export type FileText =
  | { readonly state: "loading" }
  | { readonly state: "stale" }
  | {
      readonly state: "ready"
      readonly oldText: string | null
      readonly newText: string | null
    }
  | { readonly state: "binary" }
  | { readonly state: "tooLarge"; readonly limit: number }
  | { readonly state: "error"; readonly message: string }
  | { readonly state: "missing" }

export type FileAnswer =
  | Exclude<FileText, { state: "loading" } | { state: "stale" }>
  | { readonly state: "changed" }

export interface ChangesState {
  readonly issued: number
  readonly applied: number
  readonly listing: ChangeListing | null
  readonly failure: string | null
  readonly texts: ReadonlyMap<string, FileText>
  readonly guideIssued: number
  readonly guideApplied: number
  readonly guide: GuideAnswer | null
}

export const noChanges: ChangesState = {
  issued: 0,
  applied: 0,
  listing: null,
  failure: null,
  texts: new Map(),
  guideIssued: 0,
  guideApplied: 0,
  guide: null,
}

export type ChangesEvent =
  | { readonly kind: "read"; readonly seq: number }
  | { readonly kind: "listed"; readonly seq: number; readonly listing: ChangeListing }
  | { readonly kind: "listFailed"; readonly seq: number; readonly message: string }
  | {
      readonly kind: "guideRead"
      readonly seq: number
      readonly answer: GuideAnswer | null
    }
  | {
      readonly kind: "fileAsked"
      readonly version: string
      readonly paths: readonly string[]
    }
  | {
      readonly kind: "fileRead"
      readonly version: string
      readonly path: string
      readonly answer: FileAnswer
    }

export function stepChanges(state: ChangesState, event: ChangesEvent): ChangesState {
  switch (event.kind) {
    case "read":
      if (event.seq <= state.issued) return state
      return { ...state, issued: event.seq, guideIssued: event.seq }
    case "listed": {
      if (event.seq !== state.issued) return state
      const before = state.listing
      const next = event.listing
      const same =
        before?.state === "ready" &&
        next.state === "ready" &&
        before.version === next.version
      return {
        ...state,
        applied: event.seq,
        listing: next,
        failure: null,
        texts: same ? settled(state.texts) : new Map(),
      }
    }
    case "listFailed":
      if (event.seq !== state.issued) return state
      return {
        ...state,
        applied: event.seq,
        failure: event.message,
        texts: failedStale(state.texts, event.message),
      }
    case "guideRead":
      if (event.seq !== state.guideIssued) return state
      return { ...state, guideApplied: event.seq, guide: event.answer }
    case "fileAsked": {
      const listing = state.listing
      if (listing?.state !== "ready" || listing.version !== event.version) return state
      const rows = new Map(listing.files.map((file) => [file.path, file]))
      const asked = event.paths.filter((path) => rows.has(path) && !state.texts.has(path))
      if (asked.length === 0) return state
      const texts = new Map(state.texts)
      for (const path of asked)
        texts.set(
          path,
          rows.get(path)?.status === "submodule"
            ? { state: "binary" }
            : { state: "loading" },
        )
      return { ...state, texts }
    }
    case "fileRead": {
      const listing = state.listing
      if (listing?.state !== "ready" || listing.version !== event.version) return state
      if (state.texts.get(event.path)?.state !== "loading") return state
      const texts = new Map(state.texts)
      texts.set(
        event.path,
        event.answer.state === "changed" ? { state: "stale" } : event.answer,
      )
      return { ...state, texts }
    }
  }
}

function failedStale(
  texts: ReadonlyMap<string, FileText>,
  message: string,
): ReadonlyMap<string, FileText> {
  let failed: Map<string, FileText> | null = null
  for (const [path, text] of texts) {
    if (text.state !== "stale") continue
    failed ??= new Map(texts)
    failed.set(path, { state: "error", message })
  }
  return failed ?? texts
}

function settled(texts: ReadonlyMap<string, FileText>): ReadonlyMap<string, FileText> {
  let kept: Map<string, FileText> | null = null
  for (const [path, text] of texts) {
    if (text.state !== "stale" && text.state !== "error") continue
    kept ??= new Map(texts)
    kept.delete(path)
  }
  return kept ?? texts
}

export function filesToAsk(
  state: ChangesState,
  paths: readonly string[],
): readonly string[] {
  const listing = state.listing
  if (listing?.state !== "ready") return []
  const known = new Set(listing.files.map((file) => file.path))
  return paths.filter((path) => known.has(path) && !state.texts.has(path))
}

export interface ShownGuide {
  readonly guide: ChangeGuide
  readonly current: boolean
}

export function shownGuide(state: ChangesState): ShownGuide | null {
  const listing = state.listing
  const answer = state.guide
  if (listing?.state !== "ready" || !answer?.guide || answer.root !== listing.root)
    return null
  const current = answer.version === listing.version
  return {
    current,
    guide: current ? answer.guide : earlierGuide(answer.guide, listing.files),
  }
}

export const notInTheGuide = "Not in the guide"

export function earlierGuide(
  guide: ChangeGuide,
  files: readonly ChangedFile[],
): ChangeGuide {
  const listed = new Set(files.map((file) => file.path))
  const named = new Set<string>()
  const keep = (refs: readonly FileRef[]): FileRef[] => {
    const kept: FileRef[] = []
    for (const ref of refs) {
      if (!listed.has(ref.path)) continue
      named.add(ref.path)
      kept.push({ path: ref.path })
    }
    return kept
  }
  const parts = guide.parts.map((part) => ({ ...part, files: keep(part.files) }))
  const groups = (guide.smaller?.groups ?? [])
    .map((group) => ({ label: group.label, files: keep(group.files) }))
    .filter((group) => group.files.length > 0)
  const unnamed = files
    .filter((file) => !named.has(file.path))
    .map((file) => ({ path: file.path }))
  if (unnamed.length > 0) groups.push({ label: notInTheGuide, files: unnamed })
  const smaller =
    groups.length > 0 ? { summary: guide.smaller?.summary ?? "", groups } : undefined
  return { overview: guide.overview, parts, ...(smaller ? { smaller } : {}) }
}

export type ShownText =
  | Exclude<FileText, { state: "stale" } | { state: "missing" } | { state: "error" }>
  | { readonly state: "error"; readonly message: string; readonly retry: boolean }

export const missingBase = "The base side of this file is no longer in the repository."

export function shownText(text: FileText | undefined): ShownText | undefined {
  if (text?.state === "stale") return { state: "loading" }
  if (text?.state === "missing")
    return { state: "error", message: missingBase, retry: false }
  if (text?.state === "error") return { ...text, retry: true }
  return text
}

export function hasChanges(state: ChangesState): boolean {
  return state.listing?.state === "ready" && state.listing.files.length > 0
}

export function reviewMark(gateway: string, root: string, file: ChangedFile): string {
  return JSON.stringify([
    gateway,
    root,
    file.path,
    file.oldBlob,
    file.newBlob ?? file.largeStamp,
  ])
}

export function reviewedPaths(
  marks: ReadonlySet<string>,
  gateway: string,
  listing: ChangeListing | null,
): ReadonlySet<string> {
  if (listing?.state !== "ready") return new Set()
  return new Set(
    listing.files
      .filter((file) => marks.has(reviewMark(gateway, listing.root, file)))
      .map((file) => file.path),
  )
}
