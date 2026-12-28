import type {
  DocEnded,
  DocJoined,
  DocPerson,
  DocSessionStatus,
  NotSaved,
  Refused,
} from "./doc"

export const FIRST_WAIT_MS = 500
export const LONGEST_WAIT_MS = 30_000
export const GAP_MS = 2_000
export const STEADY_MS = 10_000
export const LINGER_MS = 30_000

export interface Opened {
  readonly writer: number
  readonly canWrite: boolean
  readonly head: number
  readonly state: Uint8Array
}

export type Remembered = Omit<Opened, "head">

interface Heard {
  readonly seq: number
  readonly data: Uint8Array
}

interface Piece {
  readonly seq: number
  readonly chunks: readonly Uint8Array[]
}

interface Live {
  readonly liveId: string
  readonly piece?: Piece
  readonly people: readonly DocPerson[]
}

export type Phase =
  | { readonly at: "away" }
  | { readonly at: "joining"; readonly over: readonly string[] }
  | (Live & { readonly at: "reading"; readonly heard: readonly Heard[] })
  | (Live & {
      readonly at: "together"
      readonly upTo: number
      readonly later: readonly number[]
      readonly sending: boolean
      readonly mayFill: boolean
    })
  | { readonly at: "ended" }

export interface Delivery {
  readonly phase: Phase
  readonly round: number
  readonly linked: boolean
  readonly shown: boolean
  readonly owed: boolean
  readonly kept: boolean
  readonly alone: number
  readonly tries: number
  readonly misses: number
  readonly startOver?: Refused
  readonly leaving: boolean
}

export type JoinFailure = "no_access" | "failed" | "later"
export type SaveFailure = Refused | "missing" | "again" | "apart"
export type Timer = "retry" | "steady" | "gap" | "linger"

export type DeliveryEvent =
  | { readonly type: "linked" }
  | { readonly type: "unlinked" }
  | { readonly type: "unsure" }
  | { readonly type: "outbox"; readonly owed: boolean; readonly kept: boolean }
  | { readonly type: "remembered"; readonly remembered: Remembered }
  | { readonly type: "nothing_ready"; readonly round: number }
  | { readonly type: "left" }
  | { readonly type: "opened"; readonly round: number; readonly liveId: string }
  | { readonly type: "joined"; readonly round: number; readonly opened: Opened }
  | { readonly type: "join_failed"; readonly round: number; readonly why: JoinFailure }
  | {
      readonly type: "saved"
      readonly round: number
      readonly count: number
      readonly seq?: number
    }
  | {
      readonly type: "save_failed"
      readonly round: number
      readonly count: number
      readonly why: SaveFailure
    }
  | {
      readonly type: "changed"
      readonly liveId: string
      readonly seq: number
      readonly data: Uint8Array
      readonly more: boolean
    }
  | {
      readonly type: "presence"
      readonly liveId: string
      readonly person: DocPerson
      readonly here: boolean
    }
  | {
      readonly type: "over"
      readonly liveId: string
      readonly reason: "no_access" | "deleted" | "again"
    }
  | { readonly type: "timer"; readonly timer: Timer; readonly round: number }

export type Said =
  | { readonly say: "joined"; readonly joined: DocJoined }
  | { readonly say: "changed"; readonly update: Uint8Array }
  | { readonly say: "people"; readonly people: readonly DocPerson[] }
  | { readonly say: "access"; readonly canWrite: boolean }
  | { readonly say: "status"; readonly status: DocSessionStatus }
  | { readonly say: "ended"; readonly reason: DocEnded }

export type DeliveryEffect =
  | { readonly do: "join"; readonly round: number; readonly whole: boolean }
  | {
      readonly do: "send"
      readonly round: number
      readonly liveId: string
      readonly one: boolean
    }
  | { readonly do: "put_back" }
  | { readonly do: "give_up"; readonly reason: NotSaved }
  | { readonly do: "leave"; readonly liveId: string }
  | {
      readonly do: "wait"
      readonly timer: Timer
      readonly round: number
      readonly ms: number
    }
  | { readonly do: "tell"; readonly said: Said }

export type Step = readonly [Delivery, readonly DeliveryEffect[]]

export const newDelivery: Delivery = {
  phase: { at: "away" },
  round: 0,
  linked: false,
  shown: false,
  owed: false,
  kept: true,
  alone: 0,
  tries: 0,
  misses: 0,
  leaving: false,
}

export const newCourier: Delivery = { ...newDelivery, owed: true, leaving: true }

const tell = (said: Said): DeliveryEffect => ({ do: "tell", said })

export function deliveryStep(state: Delivery, event: DeliveryEvent): Step {
  const { phase } = state
  if (
    event.type === "opened" &&
    (event.round !== state.round || phase.at !== "joining")
  ) {
    return [state, [{ do: "leave", liveId: event.liveId }]]
  }
  if (phase.at === "ended") return [state, []]
  switch (event.type) {
    case "linked": {
      const up = { ...state, linked: true, tries: 0 }
      return phase.at === "away" ? join(up) : again(up, [])
    }
    case "unlinked":
      return again({ ...state, linked: false, tries: 0 }, [])
    case "unsure":
      return isLive(phase) ? again(state, []) : [state, []]
    case "outbox": {
      const { owed, kept } = event
      const next = { ...state, owed, kept }
      const isSending = phase.at === "together" && phase.sending
      return isDone(next) && !isSending ? end(next) : send(next, [])
    }
    case "remembered":
      return remembered(state, event.remembered)
    case "nothing_ready":
      if (event.round !== state.round || phase.at !== "together") return [state, []]
      return [{ ...state, phase: { ...phase, sending: false } }, []]
    case "left": {
      const leaving = { ...state, leaving: true }
      return isDone(leaving) ? end(leaving) : [leaving, [linger(state)]]
    }
    case "opened":
      if (phase.at !== "joining" || phase.over.includes(event.liveId)) {
        return again(state, [])
      }
      return [
        {
          ...state,
          phase: { at: "reading", liveId: event.liveId, heard: [], people: [] },
        },
        [],
      ]
    case "joined":
      return event.round === state.round ? joined(state, event.opened) : [state, []]
    case "join_failed":
      if (event.round !== state.round) return [state, []]
      return event.why === "later" ? again(state, []) : end(state, event.why)
    case "saved":
      return event.round === state.round ? saved(state, event) : [state, []]
    case "save_failed":
      return event.round === state.round ? notSaved(state, event) : [state, []]
    case "changed":
      return changed(state, event)
    case "presence":
      return presence(state, event)
    case "over":
      if (phase.at === "joining") {
        const over = [...phase.over, event.liveId]
        return [{ ...state, phase: { ...phase, over } }, []]
      }
      if (!isLive(phase) || phase.liveId !== event.liveId) return [state, []]
      return event.reason === "again" ? again(state, []) : end(state, event.reason)
    case "timer":
      return timer(state, event)
  }
}

function isDone({ leaving, owed }: Delivery): boolean {
  return leaving && !owed
}

function linger({ round }: Delivery): DeliveryEffect {
  return { do: "wait", timer: "linger", round, ms: LINGER_MS }
}

function isLive(phase: Phase): phase is Extract<Phase, Live> {
  return phase.at === "reading" || phase.at === "together"
}

function leaveOld({ phase }: Delivery): readonly DeliveryEffect[] {
  if (!isLive(phase)) return []
  const leave: DeliveryEffect = { do: "leave", liveId: phase.liveId }
  return phase.at === "together" && phase.sending ? [{ do: "put_back" }, leave] : [leave]
}

function join(state: Delivery): Step {
  return [
    { ...state, phase: { at: "joining", over: [] } },
    [{ do: "join", round: state.round, whole: state.startOver !== undefined }],
  ]
}

function again(state: Delivery, before: readonly DeliveryEffect[]): Step {
  const effects = [...before, ...leaveOld(state)]
  if (state.phase.at === "together" && !state.leaving) {
    effects.push(
      tell({ say: "status", status: "away" }),
      tell({ say: "people", people: [] }),
    )
  }
  const away: Delivery = { ...state, phase: { at: "away" }, round: state.round + 1 }
  if (!state.linked) return [away, effects]
  const next = { ...away, tries: state.tries + 1 }
  if (state.tries === 0) {
    const [joining, asked] = join(next)
    return [joining, [...effects, ...asked]]
  }
  const ms = Math.min(LONGEST_WAIT_MS, FIRST_WAIT_MS * 2 ** (state.tries - 1))
  return [next, [...effects, { do: "wait", timer: "retry", round: next.round, ms }]]
}

function giveUp(state: Delivery, reason: NotSaved): Step {
  if (!state.owed) return [state, []]
  return [{ ...state, owed: false, alone: 0, misses: 0 }, [{ do: "give_up", reason }]]
}

function end(state: Delivery, reason?: DocEnded): Step {
  const why = state.startOver ?? reason ?? "unreachable"
  const goesOnLater = state.kept && (why === "failed" || why === "unreachable")
  const [rest, given] = goesOnLater ? [state, []] : giveUp(state, why)
  const effects = [...leaveOld(state), ...given]
  if (reason !== undefined && !state.leaving) {
    effects.push(tell({ say: "ended", reason }))
  }
  return [{ ...rest, phase: { at: "ended" }, round: state.round + 1 }, effects]
}

function remembered(state: Delivery, copy: Remembered): Step {
  if (state.shown || state.leaving) return [state, []]
  const { writer, canWrite, state: update } = copy
  const joined = { writer, canWrite, update, startOver: false }
  return [
    { ...state, shown: true },
    [tell({ say: "joined", joined }), tell({ say: "status", status: "away" })],
  ]
}

function send(state: Delivery, before: readonly DeliveryEffect[]): Step {
  const { phase, round } = state
  if (phase.at !== "together" || phase.sending || !state.owed) return [state, before]
  const { liveId } = phase
  const effect: DeliveryEffect = { do: "send", round, liveId, one: state.alone > 0 }
  const mayFill = phase.later.length === 0
  return [{ ...state, phase: { ...phase, sending: true, mayFill } }, [...before, effect]]
}

function joined(before: Delivery, opened: Opened): Step {
  const { phase, startOver } = before
  if (phase.at !== "reading") return [before, []]
  const { heard, ...live } = phase
  const [state, given] =
    startOver === undefined ? [before, []] : giveUp(before, startOver)
  if (isDone(state)) {
    const [ended, effects] = end(state)
    return [ended, [...given, ...effects]]
  }
  let together: Delivery = {
    ...state,
    shown: true,
    startOver: undefined,
    phase: {
      ...live,
      at: "together",
      upTo: opened.head,
      later: [],
      sending: false,
      mayFill: false,
    },
  }
  const effects: DeliveryEffect[] = [
    ...given,
    { do: "wait", timer: "steady", round: state.round, ms: STEADY_MS },
  ]
  if (!state.leaving) {
    const { writer, canWrite, state: update } = opened
    const joined = { writer, canWrite, update, startOver: startOver !== undefined }
    effects.push(tell({ say: "joined", joined }))
    effects.push(...heard.map(({ data }) => tell({ say: "changed", update: data })))
    effects.push(tell({ say: "people", people: live.people }))
    effects.push(tell({ say: "status", status: "together" }))
  }
  for (const { seq } of heard) {
    const [next, more] = count(together, seq)
    together = next
    effects.push(...more)
  }
  return send(together, effects)
}

function count(state: Delivery, seq: number): Step {
  const { phase } = state
  if (phase.at !== "together" || seq <= phase.upTo) return [state, []]
  const later = new Set([...phase.later, seq])
  let { upTo } = phase
  while (later.delete(upTo + 1)) upTo += 1
  const next = { ...state, phase: { ...phase, upTo, later: [...later] } }
  const opens = later.size > 0 && phase.later.length === 0
  const wait: DeliveryEffect = {
    do: "wait",
    timer: "gap",
    round: state.round,
    ms: GAP_MS,
  }
  return [next, opens ? [wait] : []]
}

function saved(
  state: Delivery,
  { count: size, seq }: Extract<DeliveryEvent, { type: "saved" }>,
): Step {
  const { phase } = state
  if (phase.at !== "together" || !phase.sending) return [state, []]
  const next: Delivery = {
    ...state,
    alone: Math.max(0, state.alone - size),
    misses: 0,
    phase: { ...phase, sending: false },
  }
  if (isDone(next)) return end(next)
  const [counted, effects] = seq === undefined ? [next, []] : count(next, seq)
  return send(counted, effects)
}

function notSaved(
  state: Delivery,
  { count: size, why }: Extract<DeliveryEvent, { type: "save_failed" }>,
): Step {
  const { phase } = state
  if (phase.at !== "together" || !phase.sending) return [state, []]
  if (why === "again") return again(state, [])
  if (why === "missing" && state.misses === 0) return again({ ...state, misses: 1 }, [])
  if (why !== "read_only" && size > 1) {
    const alone = { ...state, alone: size, phase: { ...phase, sending: false } }
    return send(alone, [{ do: "put_back" }])
  }
  return lose(state, why === "missing" || why === "apart" ? "rejected" : why)
}

function lose(state: Delivery, reason: Refused): Step {
  if (state.leaving) return end({ ...state, startOver: reason })
  const [rest, given] = giveUp(state, reason)
  const before =
    reason === "read_only"
      ? [tell({ say: "access", canWrite: false }), ...given]
      : [...given]
  return again({ ...rest, startOver: reason }, before)
}

function changed(
  state: Delivery,
  event: Extract<DeliveryEvent, { type: "changed" }>,
): Step {
  const { phase } = state
  if (!isLive(phase) || phase.liveId !== event.liveId) return [state, []]
  const before = phase.piece?.seq === event.seq ? phase.piece.chunks : undefined
  const chunks = before === undefined ? [event.data] : [...before, event.data]
  if (event.more) {
    return [{ ...state, phase: { ...phase, piece: { seq: event.seq, chunks } } }, []]
  }
  const data = chunks.length === 1 ? chunks[0] : joinBytes(chunks)
  const next: Delivery = { ...state, phase: { ...phase, piece: undefined } }
  if (phase.at === "reading") {
    const heard = [...phase.heard, { seq: event.seq, data }]
    return [{ ...state, phase: { ...phase, piece: undefined, heard } }, []]
  }
  const [counted, effects] = count(next, event.seq)
  const said = state.leaving ? [] : [tell({ say: "changed", update: data })]
  return [counted, [...said, ...effects]]
}

function presence(
  state: Delivery,
  event: Extract<DeliveryEvent, { type: "presence" }>,
): Step {
  const { phase } = state
  if (!isLive(phase) || phase.liveId !== event.liveId) return [state, []]
  const { person, here } = event
  const known = phase.people.some(({ key }) => key === person.key)
  const moved = known
    ? phase.people.map((one) => (one.key === person.key ? person : one))
    : [...phase.people, person]
  const people = here ? moved : phase.people.filter(({ key }) => key !== person.key)
  const says = phase.at === "together" && !state.leaving
  return [
    { ...state, phase: { ...phase, people } },
    says ? [tell({ say: "people", people })] : [],
  ]
}

function timer(
  state: Delivery,
  { timer, round }: Extract<DeliveryEvent, { type: "timer" }>,
): Step {
  if (timer === "linger") {
    if (!state.leaving) return [state, []]
    return state.kept ? [state, [linger(state)]] : end(state)
  }
  if (round !== state.round) return [state, []]
  const { phase } = state
  switch (timer) {
    case "retry":
      return phase.at === "away" && state.linked ? join(state) : [state, []]
    case "steady":
      return [{ ...state, tries: 0 }, []]
    case "gap":
      if (phase.at !== "together" || phase.later.length === 0) return [state, []]
      if (phase.piece === undefined && !(phase.sending && phase.mayFill)) {
        return again(state, [])
      }
      return [state, [{ do: "wait", timer: "gap", round, ms: GAP_MS }]]
  }
}

export function joinBytes(parts: readonly Uint8Array[]): Uint8Array {
  const whole = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0))
  let at = 0
  for (const part of parts) {
    whole.set(part, at)
    at += part.length
  }
  return whole
}
