import type { HeldSource } from "../../cloud/application/held-source"
import { maySend, type HeldView } from "../../cloud/model/held"
import { refusalOf, type CloudRefusal } from "../../cloud/model/refusal"
import {
  afterGoingPrivate,
  nextStepToPrivate,
  pageAwaits,
  type GoingPrivate,
  type ShareRead,
} from "../model/share"
import type { PageChange } from "../model/page-change"

export interface UnseenEnd {
  readonly name: string | undefined
  readonly kind: PageChange["kind"]
  readonly refusal: CloudRefusal
  readonly isLost: boolean
}

export interface SharingPress {
  readonly watch: (shows: (change: PageChange) => boolean) => () => void
  readonly tellUnseen: (tell: (end: UnseenEnd) => void) => void
  readonly going: () => GoingPrivate | null
  readonly subscribe: (listener: () => void) => () => void
  readonly goPrivate: (leftOut: readonly string[]) => boolean
  readonly question: () => () => void
}

type Change = HeldView<ShareRead, PageChange>["change"]

export function sharingPress(held: HeldSource<ShareRead, PageChange>): SharingPress {
  const watchers = new Set<{ readonly shows: (change: PageChange) => boolean }>()
  const listeners = new Set<() => void>()
  let going: GoingPrivate | null = null
  let questions = 0
  let letGo: (() => void) | undefined
  let tell: (end: UnseenEnd) => void = () => {}
  let last = held.view().change
  let failedBefore: unknown

  const setGoing = (next: GoingPrivate | null) => {
    if (next === going) return
    going = next
    for (const listener of [...listeners]) listener()
  }
  const shownPage = () => {
    const { read } = held.view()
    if (read.kind !== "read" || read.value.standing.kind !== "page") return undefined
    return { page: read.value.standing.page, people: read.value.people ?? [] }
  }
  const nameNow = () => {
    const { read } = held.view()
    if (read.kind !== "read") return undefined
    const { standing } = read.value
    return standing.kind === "page" ? standing.page.name : standing.offer.name
  }
  const wentThrough = (before: Change, now: Change) => {
    if (before.kind !== "unsure" || now.kind !== "none") return true
    const { read } = held.view()
    return read.kind === "read" && !pageAwaits(read.value, before.change)
  }
  const staleError = () => {
    const { read } = held.view()
    return read.kind === "read" ? read.stale?.error : undefined
  }
  const unconfirmed = () => {
    const error = staleError()
    return held.view().change.kind === "confirming" && error !== failedBefore
      ? error
      : undefined
  }
  const changed = (before: Change, now: Change) => {
    if (now.kind === "confirming") failedBefore = staleError()
    const wasGoing = going !== null
    const isLost = now.kind === "unsure"
    if (
      now.kind === "refused" ||
      (isLost && questions === 0) ||
      !wentThrough(before, now)
    )
      setGoing(null)
    if (now.kind !== "refused" && now.kind !== "unsure") return
    const isShown = isLost
      ? watchers.size > 0
      : [...watchers].some(({ shows }) => shows(now.change))
    if (isShown) return
    tell({
      name: nameNow(),
      kind: wasGoing ? "make_private" : now.change.kind,
      refusal: now.refusal,
      isLost,
    })
  }
  const stopHalfway = (refusal: CloudRefusal) => {
    setGoing(null)
    if (questions === 0)
      tell({ name: nameNow(), kind: "make_private", refusal, isLost: false })
  }
  const goOn = () => {
    if (!going) return
    const { change, read } = held.view()
    const missed = unconfirmed()
    if (missed !== undefined && questions === 0) return stopHalfway(refusalOf(missed))
    if (read.kind === "reading" || change.kind !== "none") return
    if (read.kind === "failed") return stopHalfway(refusalOf(read.error))
    const shown = shownPage()
    if (shown?.page.pageId !== going.pageId) return setGoing(null)
    const after = afterGoingPrivate(going, shown.page, shown.people, change.kind)
    if (after.kind === "wait") return
    if (after.kind === "cannot") return stopHalfway(after.why)
    if (after.kind !== "send" || !held.send(after.change)) setGoing(null)
  }
  const keepOpen = () => {
    const { change } = held.view()
    const isOnItsWay =
      change.kind !== "unsure" && !maySend(change) && unconfirmed() === undefined
    if (going !== null ? change.kind !== "unsure" : isOnItsWay) {
      letGo ??= held.open()
      return
    }
    const release = letGo
    letGo = undefined
    release?.()
  }
  held.subscribe(() => {
    const { change } = held.view()
    if (change !== last) {
      const before = last
      last = change
      changed(before, change)
    }
    goOn()
    keepOpen()
  })

  return {
    watch: (shows) => {
      const watcher = { shows }
      watchers.add(watcher)
      return () => void watchers.delete(watcher)
    },
    tellUnseen: (next) => {
      tell = next
    },
    going: () => going,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    goPrivate: (leftOut) => {
      const shown = shownPage()
      if (going || !shown) return false
      const next = nextStepToPrivate(shown.page, shown.people, leftOut)
      if (next.kind !== "send") return false
      setGoing({ pageId: shown.page.pageId, leftOut })
      if (held.send(next.change)) return true
      setGoing(null)
      return false
    },
    question: () => {
      questions += 1
      return () => {
        questions -= 1
        if (questions > 0) return
        if (held.view().change.kind === "unsure") setGoing(null)
        else if (going && unconfirmed() !== undefined) {
          goOn()
          keepOpen()
        }
      }
    },
  }
}
