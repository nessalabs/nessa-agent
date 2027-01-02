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
  readonly github: string | null
  readonly branch: string | null
  readonly baseRef: string | null
  readonly baseCommit: string | null
}

export interface ChangeTotals {
  readonly files: number
  readonly additions: number
  readonly deletions: number
}

export interface OtherChange {
  readonly path: string
  readonly sessionId?: string
}

export interface OtherChanges {
  readonly files: number
  readonly items: readonly OtherChange[]
}

export interface ReadyListing {
  readonly state: "ready"
  readonly version: string
  readonly root: string
  readonly repository: ChangeRepository
  readonly files: readonly ChangedFile[]
  readonly totals: ChangeTotals
  readonly truncated: boolean
  readonly others?: OtherChanges
}

export type ChangesGlance =
  | Pick<ReadyListing, "state" | "repository" | "totals" | "truncated">
  | {
      readonly state:
        "notRepository" | "elsewhere" | "folderMissing" | "turnNotKept" | "moved"
    }

export type ChangeListing =
  | ReadyListing
  | {
      readonly state: "notRepository" | "elsewhere" | "folderMissing" | "turnNotKept"
    }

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

export type Side = "old" | "new"

export type SideText =
  | { readonly state: "loading" }
  | { readonly state: "stale" }
  | { readonly state: "ready"; readonly text: string }
  | { readonly state: "binary" }
  | { readonly state: "tooLarge"; readonly limit: number }
  | { readonly state: "error"; readonly message: string }
  | { readonly state: "missing" }

export type SideAnswer =
  | Exclude<SideText, { state: "loading" } | { state: "stale" }>
  | { readonly state: "changed" }
  | { readonly state: "moved" }

export type ReadAnswer = ChangeListing | { readonly state: "moved" }

export interface ChangesState {
  readonly issued: number
  readonly applied: number
  readonly moved: number
  readonly listing: ChangeListing | null
  readonly failure: string | null
  readonly texts: ReadonlyMap<string, SideText>
  readonly guideIssued: number
  readonly guideApplied: number
  readonly guide: GuideAnswer | null
}

export const noChanges: ChangesState = {
  issued: 0,
  applied: 0,
  moved: 0,
  listing: null,
  failure: null,
  texts: new Map(),
  guideIssued: 0,
  guideApplied: 0,
  guide: null,
}

export const movedTooOften = "The change kept moving while it was read."
export const movedReadsInARow = 2

export type ChangesEvent =
  | { readonly kind: "read"; readonly seq: number; readonly own: boolean }
  | { readonly kind: "listed"; readonly seq: number; readonly listing: ReadAnswer }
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
      readonly side: Side
      readonly answer: SideAnswer
    }

export function sideKey(path: string, side: Side): string {
  return `${side}:${path}`
}

export function sidesOf(file: ChangedFile): readonly Side[] {
  if (file.status === "submodule") return []
  const sides: Side[] = []
  if (file.oldBlob !== null) sides.push("old")
  if (file.newBlob !== null || file.largeStamp !== null) sides.push("new")
  return sides
}

export function stepChanges(state: ChangesState, event: ChangesEvent): ChangesState {
  switch (event.kind) {
    case "read":
      if (event.seq <= state.issued) return state
      return {
        ...state,
        issued: event.seq,
        guideIssued: event.seq,
        moved: event.own ? 0 : state.moved,
      }
    case "listed": {
      if (event.seq !== state.issued) return state
      const next = event.listing
      if (next.state === "moved") {
        if (state.moved < movedReadsInARow) return { ...state, moved: state.moved + 1 }
        return failed(state, event.seq, movedTooOften)
      }
      const before = state.listing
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
      return failed(state, event.seq, event.message)
    case "guideRead":
      if (event.seq !== state.guideIssued) return state
      return { ...state, guideApplied: event.seq, guide: event.answer }
    case "fileAsked": {
      const listing = state.listing
      if (listing?.state !== "ready" || listing.version !== event.version) return state
      const rows = new Map(listing.files.map((file) => [file.path, file]))
      let texts: Map<string, SideText> | null = null
      for (const path of event.paths) {
        const row = rows.get(path)
        if (!row) continue
        for (const side of sidesOf(row)) {
          const key = sideKey(path, side)
          if (state.texts.has(key)) continue
          texts ??= new Map(state.texts)
          texts.set(key, { state: "loading" })
        }
      }
      return texts ? { ...state, texts } : state
    }
    case "fileRead": {
      const listing = state.listing
      if (listing?.state !== "ready" || listing.version !== event.version) return state
      const key = sideKey(event.path, event.side)
      if (state.texts.get(key)?.state !== "loading") return state
      const texts = new Map(state.texts)
      if (event.answer.state === "moved") {
        texts.set(key, { state: "stale" })
        if (reading(state)) return { ...state, texts }
        if (state.moved < movedReadsInARow)
          return { ...state, moved: state.moved + 1, texts }
        return failed({ ...state, texts }, state.applied, movedTooOften)
      }
      texts.set(key, event.answer.state === "changed" ? { state: "stale" } : event.answer)
      return { ...state, texts }
    }
  }
}

export function reading(state: ChangesState): boolean {
  return state.issued > state.applied
}

function failed(state: ChangesState, seq: number, message: string): ChangesState {
  let texts: Map<string, SideText> | null = null
  for (const [key, text] of state.texts) {
    if (text.state !== "stale") continue
    texts ??= new Map(state.texts)
    texts.set(key, { state: "error", message })
  }
  return { ...state, applied: seq, failure: message, texts: texts ?? state.texts }
}

function settled(texts: ReadonlyMap<string, SideText>): ReadonlyMap<string, SideText> {
  let kept: Map<string, SideText> | null = null
  for (const [key, text] of texts) {
    if (text.state !== "stale" && text.state !== "error") continue
    kept ??= new Map(texts)
    kept.delete(key)
  }
  return kept ?? texts
}

export interface SideToAsk {
  readonly file: ChangedFile
  readonly side: Side
}

export function sidesToAsk(
  state: ChangesState,
  paths: readonly string[],
): readonly SideToAsk[] {
  const listing = state.listing
  if (listing?.state !== "ready") return []
  const wanted = new Set(paths)
  const asked: SideToAsk[] = []
  for (const file of listing.files) {
    if (!wanted.has(file.path)) continue
    for (const side of sidesOf(file))
      if (!state.texts.has(sideKey(file.path, side))) asked.push({ file, side })
  }
  return asked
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
  | { readonly state: "loading" }
  | {
      readonly state: "ready"
      readonly oldText: string | null
      readonly newText: string | null
    }
  | { readonly state: "binary" }
  | { readonly state: "tooLarge"; readonly limit: number }
  | { readonly state: "error"; readonly message: string; readonly retry: boolean }

export const missingBase = "The base side of this file is no longer in the repository."

export function shownText(state: ChangesState, file: ChangedFile): ShownText | undefined {
  if (file.status === "submodule") return { state: "binary" }
  const sides = sidesOf(file).map((side) => ({
    side,
    text: state.texts.get(sideKey(file.path, side)),
  }))
  if (sides.some(({ text }) => text === undefined)) return undefined
  const texts = sides.map(({ text }) => text as SideText)
  const error = texts.find((text) => text.state === "error")
  if (error?.state === "error")
    return { state: "error", message: error.message, retry: true }
  if (texts.some((text) => text.state === "missing"))
    return { state: "error", message: missingBase, retry: false }
  if (texts.some((text) => text.state === "loading" || text.state === "stale"))
    return { state: "loading" }
  if (texts.some((text) => text.state === "binary")) return { state: "binary" }
  const large = texts.find((text) => text.state === "tooLarge")
  if (large?.state === "tooLarge") return large
  const text = (side: Side) => {
    const found = sides.find((each) => each.side === side)?.text
    return found?.state === "ready" ? found.text : null
  }
  return { state: "ready", oldText: text("old"), newText: text("new") }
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
