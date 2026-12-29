import {
  answered,
  asked,
  knownId,
  nothingKnown,
  pictured,
  refused,
  shownBookmarks,
  type BookmarkChanges,
  type BookmarkPicture,
  type HeldIds,
} from "../model/bookmark-changes"
import {
  bookmarkFor,
  canBookmark,
  plainName,
  type Bookmark,
  type Bookmarks,
  type BookmarkStep,
} from "../model/bookmarks"
import {
  carrySteps,
  windowBookmarks,
  type WindowBookmark,
} from "../model/window-bookmarks"

export interface BookmarkAsk {
  readonly requestId: string
  readonly steps: readonly BookmarkStep[]
  readonly ifRevision?: number
}

export type BookmarkAnswer =
  | { readonly kind: "changed"; readonly revision: number; readonly held?: HeldIds }
  | { readonly kind: "refused"; readonly code: string }
  | { readonly kind: "unknown" }

export interface BookmarkFollower {
  told(picture: BookmarkPicture): void
  unread(): void
}

export interface BookmarksPort {
  follow(follower: BookmarkFollower): void
  change(ask: BookmarkAsk): Promise<BookmarkAnswer>
}

export interface WindowStore {
  read(): string | null
  forget(urls: readonly string[]): void
}

export interface BookmarkLimits {
  readonly steps: number
  readonly foldersDeep: number
  readonly bytes: number
  readonly name: number
  readonly address: number
}

export interface BookmarksOptions {
  readonly port: BookmarksPort
  readonly limits: BookmarkLimits
  readonly newId: () => string
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
  readonly notKept: (code: string | null) => void
  readonly fromWindow?: WindowStore
}

export type SavedBookmark =
  | { readonly kind: "added"; readonly bookmark: Bookmark }
  | { readonly kind: "held"; readonly bookmark: Bookmark }
  | { readonly kind: "notAPage" }
  | { readonly kind: "notRead" }

export interface BookmarksView {
  readonly status: "reading" | "ready" | "unread"
  readonly items: Bookmarks
}

export interface BookmarksStore {
  readonly limits: BookmarkLimits
  view(): BookmarksView
  confirmed(): Bookmarks | null
  subscribe(listener: () => void): () => void
  save(url: string, title: string | null): SavedBookmark
  change(steps: readonly BookmarkStep[]): void
  newId(): string
  known(id: string): string
}

const triesAtMost = 4

export function createBookmarks(options: BookmarksOptions): BookmarksStore {
  const { port, limits, newId } = options
  const listeners = new Set<() => void>()
  let state: BookmarkChanges = nothingKnown
  let view: BookmarksView = { status: "reading", items: [] }
  let started = false
  let sending = false
  let carrying = false
  let carriedAt = 0
  let refusesMore = false
  let together = Infinity
  let left: readonly WindowBookmark[] | null = null

  const show = (next: BookmarkChanges, status = view.status) => {
    state = next
    view = { status, items: shownBookmarks(next) }
    for (const listener of [...listeners]) listener()
  }
  const wait = (ms: number) => new Promise<void>((done) => options.after(ms, done))
  const asksUntilKnown = async (ask: BookmarkAsk): Promise<BookmarkAnswer> => {
    for (let tried = 1; ; tried++) {
      const answer = await port.change(ask)
      if (answer.kind !== "unknown" || tried === triesAtMost) return answer
      await wait(options.retryMs * tried)
    }
  }
  const send = async () => {
    if (sending) return
    sending = true
    for (;;) {
      const next = state.waiting.find((each) => each.answered === null)
      if (!next) break
      const answer = await asksUntilKnown({ requestId: next.id, steps: next.steps })
      if (answer.kind === "changed")
        show(answered(state, next.id, answer.revision, answer.held))
      else {
        show(refused(state, next.id))
        options.notKept(answer.kind === "refused" ? answer.code : null)
      }
    }
    sending = false
    await carry()
  }
  const carry = async () => {
    const { fromWindow } = options
    if (sending || carrying || !fromWindow) return
    carrying = true
    left ??= windowBookmarks(fromWindow.read())
    const forget = (urls: readonly string[]) => {
      if (urls.length === 0) return
      const gone = new Set(urls)
      left = left?.filter((each) => !gone.has(each.url)) ?? null
      fromWindow.forget(urls)
    }
    while (state.kept && state.waiting.length === 0) {
      if (state.kept.revision < carriedAt) break
      const { items } = state.kept
      forget(left.map(({ url }) => url).filter((url) => bookmarkFor(items, url) !== null))
      if (refusesMore) break
      const over = state.kept.revision
      const from = left.slice(0, together)
      const { steps, done } = carrySteps(items, from, limits, newId)
      if (done.length === 0) break
      if (steps.length > 0) {
        const ask = { requestId: newId(), steps, ifRevision: over }
        const answer = await asksUntilKnown(ask)
        if (answer.kind === "unknown") {
          refusesMore = true
          options.notKept(null)
          continue
        }
        if (answer.kind === "refused" && answer.code === "revision_moved") {
          carriedAt = over + 1
          continue
        }
        if (answer.kind === "refused") {
          if (answer.code === "invalid_request" && from.length > 1) {
            together = 1
            continue
          }
          options.notKept(answer.code)
          if (answer.code !== "invalid_request") {
            refusesMore = true
            continue
          }
        } else carriedAt = answer.revision
      }
      forget(done)
    }
    carrying = false
  }
  const start = () => {
    if (started) return
    started = true
    port.follow({
      told(picture) {
        show(pictured(state, picture), "ready")
        void carry()
      },
      unread() {
        show(state, "unread")
      },
    })
  }
  const change = (steps: readonly BookmarkStep[]) => {
    if (steps.length === 0) return
    show(asked(state, newId(), steps))
    void send()
  }

  return {
    limits,
    newId,
    view: () => view,
    confirmed: () => state.kept?.items ?? null,
    known: (id) => knownId(state, id),
    subscribe(listener) {
      listeners.add(listener)
      start()
      return () => {
        listeners.delete(listener)
      }
    },
    change,
    save(url, title) {
      if (!canBookmark(url, limits.address)) return { kind: "notAPage" }
      const held = bookmarkFor(view.items, url)
      if (held) return { kind: "held", bookmark: held }
      if (view.status !== "ready") return { kind: "notRead" }
      const at = new URL(url)
      const bookmark: Bookmark = {
        id: newId(),
        url: at.href,
        name: plainName(title ?? "", limits.name) || at.host,
        folder: null,
      }
      change([{ kind: "add", ...bookmark, before: null }])
      return { kind: "added", bookmark }
    },
  }
}
