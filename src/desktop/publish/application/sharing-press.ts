import type { HeldSource } from "../../cloud/application/held-source"
import { maySend } from "../../cloud/model/held"
import type { CloudRefusal } from "../../cloud/model/refusal"
import {
  afterGoingPrivate,
  nextStepToPrivate,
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
  readonly stopGoing: () => void
}

export function sharingPress(held: HeldSource<ShareRead, PageChange>): SharingPress {
  const watchers = new Set<{ readonly shows: (change: PageChange) => boolean }>()
  const listeners = new Set<() => void>()
  let going: GoingPrivate | null = null
  let letGo: (() => void) | undefined
  let tell: (end: UnseenEnd) => void = () => {}
  let last = held.view().change

  const setGoing = (next: GoingPrivate | null) => {
    if (next === going) return
    going = next
    for (const listener of [...listeners]) listener()
  }
  const standing = () => {
    const { read } = held.view()
    return read.kind === "read" ? read.value.standing : undefined
  }
  const shownPage = () => {
    const { read } = held.view()
    if (read.kind !== "read" || read.value.standing.kind !== "page") return undefined
    return { page: read.value.standing.page, people: read.value.people ?? [] }
  }
  const endUnseen = () => {
    if (last.kind !== "refused" && last.kind !== "unsure") return
    const { change, refusal } = last
    const isLost = last.kind === "unsure"
    const isShown = [...watchers].some(({ shows }) => shows(change))
    if (isShown || (isLost && watchers.size > 0)) return
    const at = standing()
    const kind = going ? "make_private" : change.kind
    setGoing(null)
    tell({
      name: at?.kind === "page" ? at.page.name : at?.offer.name,
      kind,
      refusal,
      isLost,
    })
  }
  const goOn = () => {
    const shown = shownPage()
    if (!going || !shown) return
    const { change } = held.view()
    const after = afterGoingPrivate(going, shown.page, shown.people, change.kind)
    if (after.kind === "send") held.send(after.change)
    else if (after.kind !== "wait") setGoing(null)
  }
  const keepOpen = () => {
    const { change } = held.view()
    const isOnItsWay = going !== null || !maySend(change)
    if (isOnItsWay && change.kind !== "unsure") {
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
      last = change
      endUnseen()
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
      setGoing({ leftOut })
      if (held.send(next.change)) return true
      setGoing(null)
      return false
    },
    stopGoing: () => setGoing(null),
  }
}
