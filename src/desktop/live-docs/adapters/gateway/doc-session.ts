import {
  DocEndReason,
  DocErrorCode,
  DocPersonKind,
  refusalAmong,
  refusalCode,
  type DocPerson as WirePerson,
} from "@nessa/client/internal"
import type { Aside, Batch, Lock, Outbox, Place } from "@nessalabs/nessa-sync-web"
import type { Keeping } from "../../application/kept"
import type {
  DocSession,
  DocSessionListener,
  Lost,
  SavedVersion,
} from "../../application/ports"
import {
  deliveryStep,
  newCourier,
  newDelivery,
  type DeliveryEffect,
  type DeliveryEvent,
  type JoinFailure,
  type Said,
  type SaveFailure,
} from "../../model/delivery"
import { notSavedReasons, type DocPerson, type NotSaved } from "../../model/doc"
import { isAccessOver } from "./access-over"
import type { DocLink } from "./doc-link"
import type { GatewayDocs } from "./gateway-docs"
import { keptCopy, type KeptCopy } from "./kept-copy"

export interface GatewayDocOptions {
  readonly place: Place
  readonly link: DocLink
  readonly after: (ms: number, run: () => void) => () => void
  readonly merge: (updates: Uint8Array[]) => Uint8Array | Promise<Uint8Array>
  readonly outbox: () => Promise<Outbox>
  readonly lockOf: (secret: Uint8Array) => Promise<Lock>
  readonly words: (updates: Uint8Array[]) => string | Promise<string>
  readonly notSaved: (lost: Lost) => Promise<void>
  readonly notLive?: () => void
  readonly keeping?: Keeping
}

export const SAVE_BYTES = 1024 * 1024

export function gatewayDocSession(options: GatewayDocOptions): DocSession {
  const first = firstJoin(options)
  return { open: (listener) => connect(options, first, listener) }
}

export function sendWhatIsLeft(options: GatewayDocOptions): Promise<void> {
  return new Promise((done) => {
    connect(options, firstJoin(options), undefined, done)
  })
}

function firstJoin({ after, notLive }: GatewayDocOptions) {
  let known: "nothing" | "can_be_live" | "settled" = "nothing"
  let open = 0
  let stopWaiting: (() => void) | undefined
  const settle = () => {
    known = "settled"
    stopWaiting?.()
    stopWaiting = undefined
  }
  const giveUp = () => {
    settle()
    notLive?.()
  }
  return {
    opened: () => {
      open += 1
      if (known === "settled") return
      stopWaiting ??= after(OPENING_MS, () => {
        stopWaiting = undefined
        if (open > 0) giveUp()
      })
    },
    closed: () => {
      open -= 1
    },
    given: () => {
      if (known === "nothing") known = "can_be_live"
    },
    refused: () => {
      if (known === "nothing") giveUp()
      else settle()
    },
    settle,
  }
}

function connect(
  options: GatewayDocOptions,
  first: ReturnType<typeof firstJoin>,
  listener: DocSessionListener | undefined,
  done?: () => void,
) {
  const { place, link, after, merge } = options
  const artifactId = place.stream
  const keeping = listener === undefined ? undefined : options.keeping
  let state = listener === undefined ? newCourier : newDelivery
  let docs: GatewayDocs | undefined
  let unfollow: (() => void) | undefined
  let quiet = listener === undefined
  let ended = false
  let isGone = false
  let box: Outbox | undefined
  let out: Batch | undefined
  let lock: Lock | undefined
  let copy: KeptCopy | undefined
  let typist: string | undefined
  let opening: Promise<void> | undefined
  const telling = new Set<string>()
  let caret: { at: Uint8Array | null; round: number } | undefined
  let showing = false
  const timers = new Map<string, () => void>()
  const versionsAsked = new Set<(saved: SavedVersion) => void>()
  let isSavingVersion = false
  const events: DeliveryEvent[] = []
  let stepping = false

  const dispatch = (event: DeliveryEvent) => {
    if (isGone) return
    events.push(event)
    if (stepping) return
    stepping = true
    try {
      for (let next = events.shift(); next; next = events.shift()) {
        const [after, effects] = deliveryStep(state, next)
        state = after
        for (const effect of effects) perform(effect)
        if (state.phase.at === "ended" && !ended) close()
      }
    } finally {
      stepping = false
    }
    void saveVersionOnceSent()
  }

  const perform = (effect: DeliveryEffect) => {
    switch (effect.do) {
      case "join":
        void join(effect.round, effect.whole)
        break
      case "send":
        void send(effect.round, effect.liveId, effect.one ? 0 : SAVE_BYTES)
        break
      case "put_back":
        putBack()
        break
      case "give_up":
        putBack()
        box?.giveUp(effect.reason)
        break
      case "leave":
        void leave(effect.liveId)
        break
      case "wait": {
        const { timer, round, ms } = effect
        timers.get(timer)?.()
        timers.set(
          timer,
          after(ms, () => {
            timers.delete(timer)
            dispatch({ type: "timer", timer, round })
          }),
        )
        break
      }
      case "tell":
        if (quiet || listener === undefined) break
        try {
          tell(listener, effect.said)
        } catch (cause) {
          console.error("A live document's listener failed", cause)
        }
    }
  }

  const tell = (listener: DocSessionListener, said: Said) => {
    switch (said.say) {
      case "joined":
        first.settle()
        return listener.joined(said.joined)
      case "changed":
        copy?.heard(said.update)
        return listener.changed(said.update)
      case "people":
        return listener.people(said.people)
      case "access":
        copy?.mayWrite(said.canWrite)
        return listener.access(said.canWrite)
      case "status":
        return listener.status(said.status)
      case "ended":
        quiet = true
        first.settle()
        return listener.ended(said.reason)
    }
  }

  if (listener !== undefined) first.opened()

  const openBox = () => {
    opening ??= options.outbox().then(
      (opened) => {
        box = opened
        if (ended) return closeBox()
        opened.onChange(look)
        look()
      },
      (cause: unknown) => {
        opening = undefined
        if (ended) done?.()
        throw cause
      },
    )
    return opening
  }

  const look = () => {
    if (box === undefined || (listener === undefined && lock === undefined)) return
    const { unsent, isKept, aside } = box.view()
    dispatch({ type: "outbox", owed: unsent.length > 0, kept: isKept })
    showLost(box, aside)
    void closeBox()
  }

  const showLost = (from: Outbox, aside: readonly Aside[]) => {
    const fresh = aside.filter(({ id }) => !telling.has(id))
    for (const reason of new Set(fresh.map((one) => one.reason))) {
      void tellLost(
        from,
        fresh.filter((one) => one.reason === reason),
        reason,
      )
    }
  }

  const tellLost = async (from: Outbox, lost: readonly Aside[], reason: string) => {
    const ids = lost.map(({ id }) => id)
    ids.forEach((id) => telling.add(id))
    let dropped = false
    try {
      const words = await wordsOf(lost)
      const shown = { id: ids[0] ?? "", reason: reasonOf(reason), words: words ?? "" }
      await options.notSaved(shown)
      if (words !== undefined) {
        from.dropAside(ids)
        dropped = true
      }
    } catch (cause) {
      console.error("Typing that was lost could not be shown", cause)
    } finally {
      if (!dropped) ids.forEach((id) => telling.delete(id))
    }
  }

  const wordsOf = async (lost: readonly Aside[]) => {
    try {
      return await options.words(lost.map(({ bytes }) => bytes))
    } catch (cause) {
      console.error("The words that were lost could not be read", cause)
      return undefined
    }
  }

  const closeBox = async () => {
    if (!ended || box === undefined) return
    if (box.view().aside.length > 0) {
      done?.()
      return
    }
    const closing = box
    box = undefined
    await closing.close().catch(ignore)
    done?.()
  }

  const have = () => {
    try {
      return listener?.have()
    } catch (cause) {
      console.error("A live document's listener failed", cause)
      return undefined
    }
  }

  const theirs = async (from: GatewayDocs) => {
    await openBox()
    const secret = await from.personKey()
    const next = await options.lockOf(secret)
    const mayKeep = (await keeping?.keys.keep(place.scope, secret)) ?? false
    if (typist !== next.key && !state.shown && lock === undefined) {
      copy?.close()
      copy = undefined
      typist = next.key
    }
    if (typist !== next.key) throw new AnotherPerson()
    if (mayKeep) await openCopy(next)
    if (ended || lock !== undefined) return
    try {
      await keepOnDisk(next)
    } catch (cause) {
      if (listener === undefined) throw cause
      console.error("Unsent typing can't be kept on disk yet", cause)
      keepLater(next, DISK_WAIT_MS)
    }
  }

  const openCopy = async (next: Lock) => {
    if (keeping === undefined || copy !== undefined || quiet) return
    const opened = await keptCopy(keeping, place, next).catch((cause: unknown) => {
      console.error("This document can't be kept here", cause)
    })
    if (opened === undefined) return
    if (copy !== undefined || quiet || ended) {
      opened.close()
      return
    }
    copy = opened
    opened.onStale(() => {
      if (copy === opened) dispatch({ type: "unsure" })
    })
  }

  const showWhatIsKept = async () => {
    const secret = await keeping?.keys.read(place.scope)
    if (secret === undefined || quiet) return
    const next = await options.lockOf(secret)
    if (typist !== undefined || quiet) return
    typist = next.key
    await openCopy(next)
    if (copy === undefined) return
    const remembered = await copy.remembered()
    if (remembered === undefined || quiet || state.shown) return
    await openBox()
    await keepOnDisk(next)
    dispatch({ type: "remembered", remembered })
  }

  const shutOut = () => {
    copy?.shutOut()
    copy = undefined
  }

  const keepOnDisk = async (next: Lock) => {
    if (box === undefined) throw new Error("There is nothing to keep typing in")
    await box.unlock(next, { takeOver: listener === undefined })
    lock = next
    look()
  }

  const keepLater = (next: Lock, ms: number) => {
    if (ended) return
    timers.get("disk")?.()
    const again = after(ms, () => {
      timers.delete("disk")
      if (ended || lock !== undefined) return
      keepOnDisk(next).catch(() => keepLater(next, Math.min(ms * 2, DISK_WAIT_MOST_MS)))
    })
    timers.set("disk", again)
  }

  const join = async (round: number, whole: boolean) => {
    const from = docs
    if (from === undefined) return
    try {
      await startedFromDisk
      const key = theirs(from)
      key.catch(ignore)
      if (listener === undefined || (keeping !== undefined && copy === undefined)) {
        await key
      }
      const looked = quiet ? undefined : await copy?.look().catch(notKept)
      if (isGone || state.round !== round) return
      const needsAll = whole || quiet || copy !== undefined
      const joined = await from.join(artifactId, needsAll ? undefined : have())
      if (!quiet) first.given()
      dispatch({ type: "opened", round, liveId: joined.liveId })
      if (state.round !== round) return
      const { writer, canWrite, head } = joined
      const [read] = await Promise.all([from.state(joined), key])
      if (looked !== undefined && state.round === round) {
        copy?.letIn(looked, read, { canWrite, startsOver: whole, from })
      }
      dispatch({
        type: "joined",
        round,
        opened: { writer, canWrite, head, state: read },
      })
      if (state.round === round && state.phase.at === "together") copy?.joined()
    } catch (cause) {
      const why = joinFailure(cause)
      if (why !== "later" && state.round === round && !quiet) first.refused()
      if (isAccessOver(cause) && state.round === round) shutOut()
      dispatch({ type: "join_failed", round, why })
    }
  }

  const leaveTimers = new Map<string, () => void>()

  const leave = async (liveId: string, tries = LEAVE_TRIES) => {
    leaveTimers.delete(liveId)
    if (isGone) return
    try {
      await docs?.leave(liveId)
    } catch (cause) {
      if (isGone || saveFailure(cause) !== "again" || !answered(cause) || tries === 1)
        return
      leaveTimers.set(
        liveId,
        after(LEAVE_WAIT_MS, () => {
          void leave(liveId, tries - 1)
        }),
      )
    }
  }

  const putBack = () => {
    if (out !== undefined) box?.unanswered(out)
    out = undefined
  }

  const send = async (round: number, liveId: string, most: number) => {
    const to = docs
    const from = box
    const batch = from?.next(most)
    if (to === undefined || from === undefined || batch === undefined) {
      dispatch({ type: "nothing_ready", round })
      return
    }
    out = batch
    const updates = batch.changes.map(({ bytes }) => bytes)
    const count = updates.length
    let update: Uint8Array
    try {
      update = count > 1 ? await merge(updates) : (updates[0] ?? new Uint8Array())
    } catch {
      dispatch({ type: "save_failed", round, count, why: "apart" })
      return
    }
    try {
      const seq = await to.change(liveId, update)
      if (out === batch) out = undefined
      from.answered(batch, copy)
      dispatch({ type: "saved", round, count, seq })
    } catch (cause) {
      dispatch({ type: "save_failed", round, count, why: saveFailure(cause) })
    }
  }

  const saveVersionOnceSent = async () => {
    if (versionsAsked.size === 0 || isSavingVersion) return
    if (ended || quiet) return answerVersion({ refused: "away" })
    const { phase } = state
    if (phase.at !== "together" || docs === undefined || box === undefined) return
    if (out !== undefined || box.view().unsent.length > 0) return
    isSavingVersion = true
    const asked = [...versionsAsked]
    const saved = await docs.saveVersion(phase.liveId).then(
      (version): SavedVersion => ({ version }),
      (cause: unknown): SavedVersion => ({ refused: versionFailure(cause) }),
    )
    isSavingVersion = false
    answerVersion(saved, asked)
    void saveVersionOnceSent()
  }

  const answerVersion = (saved: SavedVersion, asked = [...versionsAsked]) => {
    for (const answer of asked) answer(saved)
  }

  const show = async () => {
    if (showing) return
    showing = true
    while (caret !== undefined && state.phase.at === "together" && docs !== undefined) {
      const { at, round } = caret
      caret = undefined
      if (round !== state.round) break
      await docs.presence(state.phase.liveId, at).catch(ignore)
    }
    showing = false
  }

  const isAt = (liveId: string) => {
    const { phase } = state
    return (phase.at === "reading" || phase.at === "together") && phase.liveId === liveId
  }

  const removed = () => {
    if (!quiet || ended || box?.view().isKept === false) return
    isGone = true
    leaveTimers.forEach((cancel) => cancel())
    leaveTimers.clear()
    close()
  }

  const startedFromDisk = showWhatIsKept().catch(notKept)

  const stop = link.follow((next) => {
    if (next !== undefined && next !== docs) {
      unfollow?.()
      unfollow = next.follow({
        changed: ({ liveId, seq, data, more }) =>
          dispatch({ type: "changed", liveId, seq, data, more }),
        presence: ({ liveId, writer, by, here, at }) =>
          dispatch({ type: "presence", liveId, person: person(writer, by, at), here }),
        ended: (liveId, reason) => {
          const why = overReasons[reason]
          if (why !== "again" && isAt(liveId)) shutOut()
          dispatch({ type: "over", liveId, reason: why })
        },
        unreadable: () => dispatch({ type: "unsure" }),
      })
    }
    docs = next ?? docs
    dispatch({ type: next === undefined ? "unlinked" : "linked" })
  }, removed)

  const close = () => {
    ended = true
    stop()
    unfollow?.()
    timers.forEach((cancel) => cancel())
    timers.clear()
    copy?.close()
    copy = undefined
    answerVersion({ refused: "away" })
    if (opening === undefined) done?.()
    void closeBox()
  }

  return {
    change: (data: Uint8Array) => {
      if (quiet) return
      copy?.typed()
      box?.add(data)
    },
    presence: (at: Uint8Array | null) => {
      if (quiet || state.phase.at !== "together") return
      caret = { at, round: state.round }
      void show()
    },
    saveVersion: () =>
      new Promise<SavedVersion>((resolve) => {
        const answer = (saved: SavedVersion) => {
          stopWaiting()
          versionsAsked.delete(answer)
          resolve(saved)
        }
        const stopWaiting = after(SAVE_VERSION_MS, () => answer({ refused: "away" }))
        versionsAsked.add(answer)
        void saveVersionOnceSent()
      }),
    leave: () => {
      if (quiet) return
      quiet = true
      answerVersion({ refused: "away" })
      first.closed()
      dispatch({ type: "left" })
    },
  }
}

const OPENING_MS = 10_000
const DISK_WAIT_MS = 1_000
const DISK_WAIT_MOST_MS = 60_000
const LEAVE_TRIES = 5
const SAVE_VERSION_MS = 10_000
const LEAVE_WAIT_MS = 1_000

class AnotherPerson extends Error {}

const docRefusal = refusalAmong(DocErrorCode)

function ignore() {}

function notKept(cause: unknown): undefined {
  console.error("What is kept of a document could not be read", cause)
}

const answersOfAnyMethod: ReadonlySet<string> = new Set([
  "invalid_request",
  "busy",
  "unavailable",
])

function answered(cause: unknown): boolean {
  const code = refusalCode(cause)
  const isShared = code !== undefined && answersOfAnyMethod.has(code)
  return isShared || docRefusal(cause) !== undefined
}

function person(writer: number, by: WirePerson, at?: Uint8Array): DocPerson {
  const key = String(writer)
  const agent = by.kind === DocPersonKind.Agent
  return {
    key,
    id: by.person === undefined ? key : `${agent ? "agent" : "person"}:${by.person}`,
    name: by.name,
    kind: agent ? "agent" : "person",
    ...(at === undefined ? {} : { at }),
  }
}

const overReasons = {
  [DocEndReason.AccessEnded]: "no_access",
  [DocEndReason.Removed]: "deleted",
  [DocEndReason.Behind]: "again",
  [DocEndReason.Reload]: "again",
} as const satisfies Record<DocEndReason, string>

const joinFailures: Readonly<Record<DocErrorCode, JoinFailure>> = {
  [DocErrorCode.ArtifactNotFound]: "no_access",
  [DocErrorCode.NotSupported]: "failed",
  [DocErrorCode.NotADocument]: "failed",
  [DocErrorCode.ReadOnly]: "failed",
  [DocErrorCode.InvalidChange]: "failed",
  [DocErrorCode.DocTooLarge]: "failed",
  [DocErrorCode.VersionLimitReached]: "failed",
  [DocErrorCode.MissingChanges]: "later",
  [DocErrorCode.LiveLimitReached]: "later",
  [DocErrorCode.LiveEnded]: "later",
}

const saveFailures: Readonly<Record<DocErrorCode, SaveFailure>> = {
  [DocErrorCode.ReadOnly]: "read_only",
  [DocErrorCode.DocTooLarge]: "too_large",
  [DocErrorCode.InvalidChange]: "rejected",
  [DocErrorCode.MissingChanges]: "missing",
  [DocErrorCode.ArtifactNotFound]: "again",
  [DocErrorCode.NotSupported]: "again",
  [DocErrorCode.NotADocument]: "again",
  [DocErrorCode.LiveLimitReached]: "again",
  [DocErrorCode.LiveEnded]: "again",
  [DocErrorCode.VersionLimitReached]: "again",
}

const refusedForGood: ReadonlySet<string> = new Set([
  "not_allowed",
  "invalid_request",
  "not_supported",
])

function joinFailure(cause: unknown): JoinFailure {
  if (cause instanceof AnotherPerson) return "failed"
  const refusal = docRefusal(cause)
  if (refusal !== undefined) return joinFailures[refusal]
  const code = refusalCode(cause)
  return code !== undefined && refusedForGood.has(code) ? "failed" : "later"
}

function reasonOf(reason: string): NotSaved {
  return notSavedReasons.find((one) => one === reason) ?? "rejected"
}

function versionFailure(cause: unknown) {
  const refusal = docRefusal(cause)
  if (refusal === DocErrorCode.ReadOnly) return "read_only"
  return refusal === DocErrorCode.VersionLimitReached ? "full" : "away"
}

function saveFailure(cause: unknown): SaveFailure {
  const refusal = docRefusal(cause)
  if (refusal !== undefined) return saveFailures[refusal]
  return refusalCode(cause) === "invalid_request" ? "rejected" : "again"
}
