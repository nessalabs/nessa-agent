import {
  DocEndReason,
  DocErrorCode,
  DocPersonKind,
  NessaDocError,
  type DocPerson as WirePerson,
  type DocsApi,
} from "@nessa/client"
import type { DocSession, DocSessionListener } from "../../application/ports"
import {
  deliveryStep,
  newDelivery,
  type DeliveryEffect,
  type DeliveryEvent,
  type JoinFailure,
  type Said,
  type SaveFailure,
} from "../../model/delivery"
import type { DocPerson, NotSaved } from "../../model/doc"
import type { DocLink } from "./doc-link"

export interface GatewayDocOptions {
  readonly artifactId: string
  readonly link: DocLink
  readonly after: (ms: number, run: () => void) => () => void
  readonly merge: (updates: Uint8Array[]) => Uint8Array | Promise<Uint8Array>
  readonly notSaved: (reason: NotSaved) => void
  readonly notLive?: () => void
}

export function gatewayDocSession(options: GatewayDocOptions): DocSession {
  const first = firstJoin(options)
  return { open: (listener) => connect(options, first, listener) }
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
  listener: DocSessionListener,
) {
  const { artifactId, link, after, merge } = options
  let state = newDelivery
  let docs: DocsApi | undefined
  let unfollow: (() => void) | undefined
  let quiet = false
  let caret: { at: Uint8Array | null; round: number } | undefined
  let showing = false
  const timers = new Map<string, () => void>()
  const events: DeliveryEvent[] = []
  let stepping = false

  const dispatch = (event: DeliveryEvent) => {
    events.push(event)
    if (stepping) return
    stepping = true
    try {
      for (let next = events.shift(); next; next = events.shift()) {
        const [after, effects] = deliveryStep(state, next)
        state = after
        for (const effect of effects) perform(effect)
        if (state.phase.at === "ended") close()
      }
    } finally {
      stepping = false
    }
  }

  const perform = (effect: DeliveryEffect) => {
    switch (effect.do) {
      case "join":
        void join(effect.round, effect.whole)
        break
      case "save":
        void save(effect.round, effect.liveId, effect.updates)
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
        if (quiet && effect.said.say !== "not_saved") break
        try {
          tell(effect.said)
        } catch (cause) {
          console.error("A live document's listener failed", cause)
        }
    }
  }

  const tell = (said: Said) => {
    switch (said.say) {
      case "joined":
        first.settle()
        return listener.joined(said.joined)
      case "changed":
        return listener.changed(said.update)
      case "people":
        return listener.people(said.people)
      case "access":
        return listener.access(said.canWrite)
      case "status":
        return listener.status(said.status)
      case "not_saved":
        return options.notSaved(said.reason)
      case "ended":
        quiet = true
        first.settle()
        return listener.ended(said.reason)
    }
  }

  first.opened()

  const have = () => {
    try {
      return listener.have()
    } catch (cause) {
      console.error("A live document's listener failed", cause)
      return undefined
    }
  }

  const join = async (round: number, whole: boolean) => {
    const from = docs
    if (from === undefined) return
    try {
      const joined = await from.join(artifactId, whole || quiet ? undefined : have())
      if (!quiet) first.given()
      dispatch({ type: "opened", round, liveId: joined.liveId })
      if (state.round !== round) return
      const { writer, canWrite, head } = joined
      const opened = { writer, canWrite, head, state: await from.state(joined) }
      dispatch({ type: "joined", round, opened })
    } catch (cause) {
      const why = joinFailure(cause)
      if (why !== "later" && state.round === round && !quiet) first.refused()
      dispatch({ type: "join_failed", round, why })
    }
  }

  const leave = async (liveId: string, tries = LEAVE_TRIES) => {
    try {
      await docs?.leave(liveId)
    } catch (cause) {
      if (saveFailure(cause) !== "again" || !answered(cause) || tries === 1) return
      after(LEAVE_WAIT_MS, () => void leave(liveId, tries - 1))
    }
  }

  const save = async (round: number, liveId: string, updates: readonly Uint8Array[]) => {
    const to = docs
    if (to === undefined) return
    let update: Uint8Array
    try {
      update =
        updates.length > 1 ? await merge([...updates]) : (updates[0] ?? new Uint8Array())
    } catch {
      dispatch({ type: "save_failed", round, why: "apart" })
      return
    }
    try {
      const seq = await to.change(liveId, update)
      dispatch({ type: "saved", round, seq })
    } catch (cause) {
      dispatch({ type: "save_failed", round, why: saveFailure(cause) })
    }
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

  const stop = link.follow((next) => {
    if (next !== undefined && next !== docs) {
      unfollow?.()
      unfollow = next.follow({
        changed: ({ liveId, seq, data, more }) =>
          dispatch({ type: "changed", liveId, seq, data, more }),
        presence: ({ liveId, writer, by, here, at }) =>
          dispatch({ type: "presence", liveId, person: person(writer, by, at), here }),
        ended: (liveId, reason) =>
          dispatch({ type: "over", liveId, reason: overReasons[reason] }),
        unreadable: () => dispatch({ type: "unsure" }),
      })
    }
    docs = next ?? docs
    dispatch({ type: next === undefined ? "unlinked" : "linked" })
  })

  const close = () => {
    stop()
    unfollow?.()
    timers.forEach((cancel) => cancel())
    timers.clear()
  }

  return {
    change: (data: Uint8Array) => {
      if (!quiet) dispatch({ type: "typed", data })
    },
    presence: (at: Uint8Array | null) => {
      if (quiet || state.phase.at !== "together") return
      caret = { at, round: state.round }
      void show()
    },
    leave: () => {
      if (quiet) return
      quiet = true
      first.closed()
      dispatch({ type: "left" })
    },
  }
}

const OPENING_MS = 10_000
const LEAVE_TRIES = 5
const LEAVE_WAIT_MS = 1_000

function ignore() {}

function answered(cause: unknown): boolean {
  return cause instanceof NessaDocError && cause.refusal !== undefined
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
  [DocErrorCode.NotAvailableYet]: "failed",
  [DocErrorCode.InvalidRequest]: "failed",
  [DocErrorCode.NotADocument]: "failed",
  [DocErrorCode.ReadOnly]: "failed",
  [DocErrorCode.InvalidChange]: "failed",
  [DocErrorCode.TooLarge]: "failed",
  [DocErrorCode.VersionCap]: "failed",
  [DocErrorCode.MissingChanges]: "later",
  [DocErrorCode.LiveFull]: "later",
  [DocErrorCode.LiveEnded]: "later",
  [DocErrorCode.TemporarilyUnavailable]: "later",
  [DocErrorCode.AuditUnavailable]: "later",
}

const saveFailures: Readonly<Record<DocErrorCode, SaveFailure>> = {
  [DocErrorCode.ReadOnly]: "read_only",
  [DocErrorCode.TooLarge]: "too_large",
  [DocErrorCode.InvalidChange]: "rejected",
  [DocErrorCode.InvalidRequest]: "rejected",
  [DocErrorCode.MissingChanges]: "missing",
  [DocErrorCode.ArtifactNotFound]: "again",
  [DocErrorCode.NotAvailableYet]: "again",
  [DocErrorCode.NotADocument]: "again",
  [DocErrorCode.LiveFull]: "again",
  [DocErrorCode.LiveEnded]: "again",
  [DocErrorCode.VersionCap]: "again",
  [DocErrorCode.TemporarilyUnavailable]: "again",
  [DocErrorCode.AuditUnavailable]: "again",
}

const refusedForGood = new Set(["forbidden", "unknown_method"])

function joinFailure(cause: unknown): JoinFailure {
  if (!(cause instanceof NessaDocError)) return "later"
  if (cause.refusal !== undefined) return joinFailures[cause.refusal]
  return cause.code !== undefined && refusedForGood.has(cause.code) ? "failed" : "later"
}

function saveFailure(cause: unknown): SaveFailure {
  if (!(cause instanceof NessaDocError) || cause.refusal === undefined) return "again"
  return saveFailures[cause.refusal]
}
