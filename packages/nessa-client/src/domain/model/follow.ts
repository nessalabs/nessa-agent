export interface Part<Change> {
  readonly change?: Change
  readonly place?: string
  readonly whole?: boolean
  readonly more?: boolean
}

export interface Taken<Change> {
  readonly start: boolean
  readonly changes: readonly Change[]
  readonly more: boolean
  readonly place?: string
}

export type FollowState = "opening" | "live" | "catching up" | "waiting"

export type Ending<Refusal> =
  | { readonly again: true; readonly code?: string }
  | { readonly again: false; readonly refusal: Refusal }

interface Chain<Change> {
  readonly change: Change
  readonly before: Chain<Change> | undefined
}

interface Waiting<Change> {
  readonly start: boolean
  readonly last: Chain<Change> | undefined
  readonly used: number
  readonly facts: boolean
  readonly more: boolean
  readonly place: string | undefined
}

interface Served {
  readonly at: "following"
  readonly heard: boolean
  readonly level: boolean
}

type Phase<Refusal> =
  | { readonly at: "between"; readonly resting?: { readonly code?: string } }
  | Served
  | { readonly at: "refused"; readonly refusal: Refusal }
  | { readonly at: "over" }

export interface Follow<Change, Refusal> {
  readonly room: number
  readonly phase: Phase<Refusal>
  readonly connected: boolean
  readonly open: number
  readonly tries: number
  readonly waiting: Waiting<Change> | undefined
  readonly starting: boolean
  readonly halfway: boolean
  readonly shownWhole: boolean
  readonly place: string | undefined
}

export const FOLLOW_ROOM = 16
export const FOLLOW_STEADY_MS = 10_000

export function newFollow<Change, Refusal>(options: {
  readonly after?: string
  readonly shown?: boolean
  readonly connected: boolean
  readonly room?: number
}): Follow<Change, Refusal> {
  return {
    room: options.room ?? FOLLOW_ROOM,
    phase: { at: "between" },
    connected: options.connected,
    open: 0,
    tries: 0,
    waiting: undefined,
    starting: false,
    halfway: false,
    shownWhole: options.shown ?? options.after !== undefined,
    place: options.after,
  }
}

const holdsBack = (follow: Follow<unknown, unknown>) =>
  follow.starting && follow.shownWhole

export const canTake = (follow: Follow<unknown, unknown>): boolean =>
  follow.phase.at !== "over" && follow.waiting !== undefined && !holdsBack(follow)

export const canOpen = (follow: Follow<unknown, unknown>): boolean =>
  follow.phase.at === "between" &&
  follow.phase.resting === undefined &&
  follow.connected &&
  !canTake(follow)

export const opensAfter = (follow: Follow<unknown, unknown>): string | undefined =>
  follow.waiting ? follow.waiting.place : follow.place

export function stateOf(
  follow: Follow<unknown, unknown>,
): { readonly state: FollowState; readonly code?: string } | undefined {
  const { phase } = follow
  if (phase.at === "refused" || phase.at === "over") return undefined
  if (phase.at === "between" && !follow.connected) return { state: "waiting" }
  if (phase.at === "between" && phase.resting)
    return { state: "waiting", ...phase.resting }
  if (phase.at === "following" && phase.level) return { state: "live" }
  return { state: follow.shownWhole ? "catching up" : "opening" }
}

export const connected = <Change, Refusal>(
  follow: Follow<Change, Refusal>,
): Follow<Change, Refusal> => ({ ...follow, connected: true })

export function lost<Change, Refusal>(
  follow: Follow<Change, Refusal>,
): Follow<Change, Refusal> {
  const away = { ...follow, connected: false }
  return follow.phase.at === "following" ? { ...away, phase: { at: "between" } } : away
}

export function opened<Change, Refusal>(
  follow: Follow<Change, Refusal>,
): Follow<Change, Refusal> | undefined {
  if (!canOpen(follow)) return undefined
  return {
    ...follow,
    open: follow.open + 1,
    phase: { at: "following", heard: false, level: false },
  }
}

export function rested<Change, Refusal>(
  follow: Follow<Change, Refusal>,
): Follow<Change, Refusal> {
  return follow.phase.at === "between" ? { ...follow, phase: { at: "between" } } : follow
}

export const steady = <Change, Refusal>(
  follow: Follow<Change, Refusal>,
  open: number,
): Follow<Change, Refusal> =>
  isServed(follow, open) && stateOf(follow)?.state === "live"
    ? { ...follow, tries: 0 }
    : follow

const isServed = (follow: Follow<unknown, unknown>, open: number): boolean =>
  follow.phase.at === "following" && follow.open === open

export function received<Change, Refusal>(
  follow: Follow<Change, Refusal>,
  open: number,
  part: Part<Change>,
): { readonly follow: Follow<Change, Refusal>; readonly stop: boolean } {
  if (follow.phase.at !== "following" || follow.open !== open)
    return { follow, stop: false }
  const more = part.more === true
  const inStart = part.whole === true || follow.starting
  const hasChange = part.change !== undefined
  const before = part.whole ? undefined : follow.waiting
  const fact = part.place === undefined && hasChange && !follow.phase.heard
  const counted = fact && before?.facts === true ? 0 : Number(hasChange)
  const used = inStart ? Math.max(1, before?.used ?? 0) : (before?.used ?? 0) + counted
  if (!inStart && used > follow.room) {
    return { follow: { ...follow, phase: { at: "between" } }, stop: true }
  }
  const place = part.whole ? part.place : (part.place ?? opensAfter(follow))
  const waiting =
    part.whole || before || hasChange || (follow.halfway && !more)
      ? {
          start: part.whole === true || before?.start === true,
          last:
            part.change === undefined
              ? before?.last
              : { change: part.change, before: before?.last },
          used,
          facts: fact || before?.facts === true,
          more,
          place,
        }
      : undefined
  const starting = inStart && more
  const nothingNew = !waiting || (!waiting.start && !waiting.last)
  const heard = follow.phase.heard || !more
  const replacesALog = part.whole === true && (more || part.place !== undefined)
  const staysLevel = follow.phase.level && !replacesALog
  const level = heard && !starting && (staysLevel || nothingNew)
  return {
    follow: {
      ...follow,
      waiting,
      starting,
      place: waiting ? follow.place : place,
      shownWhole: follow.shownWhole || (!starting && nothingNew),
      phase: { at: "following", heard, level },
    },
    stop: false,
  }
}

function inOrder<Change>(last: Chain<Change> | undefined): readonly Change[] {
  const changes: Change[] = []
  for (let link = last; link; link = link.before) changes.push(link.change)
  return changes.reverse()
}

export function take<Change, Refusal>(
  follow: Follow<Change, Refusal>,
):
  | { readonly follow: Follow<Change, Refusal>; readonly taken: Taken<Change> }
  | undefined {
  if (!canTake(follow) || !follow.waiting) return undefined
  const { start, last, more, place } = follow.waiting
  const { phase } = follow
  return {
    follow: {
      ...follow,
      waiting: undefined,
      halfway: more,
      place,
      shownWhole: follow.shownWhole || !follow.starting,
      phase:
        phase.at === "following"
          ? { ...phase, level: phase.heard && !follow.starting }
          : phase,
    },
    taken: {
      start,
      changes: inOrder(last),
      more,
      ...(place === undefined ? {} : { place }),
    },
  }
}

export function ended<Change, Refusal>(
  follow: Follow<Change, Refusal>,
  open: number,
  ending: Ending<Refusal>,
): Follow<Change, Refusal> {
  if (!isServed(follow, open)) return follow
  if (!ending.again) {
    return { ...follow, phase: { at: "refused", refusal: ending.refusal } }
  }
  const resting = ending.code === undefined ? {} : { code: ending.code }
  return { ...follow, tries: follow.tries + 1, phase: { at: "between", resting } }
}

export function gone<Change, Refusal>(
  follow: Follow<Change, Refusal>,
  refusal: Refusal,
): Follow<Change, Refusal> {
  const { at } = follow.phase
  if (at === "refused" || at === "over") return follow
  return { ...follow, connected: false, phase: { at: "refused", refusal } }
}

export function unanswered<Change, Refusal>(
  follow: Follow<Change, Refusal>,
  open: number,
): { readonly follow: Follow<Change, Refusal>; readonly stop: boolean } {
  const stop = isServed(follow, open)
  return { follow: ended(follow, open, { again: true }), stop }
}

export function thrown<Change, Refusal>(
  follow: Follow<Change, Refusal>,
): { readonly follow: Follow<Change, Refusal>; readonly refusal: Refusal } | undefined {
  if (follow.phase.at !== "refused" || canTake(follow)) return undefined
  return { follow: over(follow), refusal: follow.phase.refusal }
}

export function left<Change, Refusal>(
  follow: Follow<Change, Refusal>,
): { readonly follow: Follow<Change, Refusal>; readonly stop: boolean } {
  return { follow: over(follow), stop: follow.phase.at === "following" }
}

const over = <Change, Refusal>(
  follow: Follow<Change, Refusal>,
): Follow<Change, Refusal> => ({
  ...follow,
  phase: { at: "over" },
  waiting: undefined,
  starting: false,
})
