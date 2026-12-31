import {
  pullFreshMs,
  readAgainMs,
  type PullAsk,
  type PullRead,
} from "../model/pull-checks"

export type PullPlace = {
  readonly gateway: string
  readonly read: (pull: PullAsk) => Promise<PullRead>
}

export type PullChecks = {
  readonly subscribe: (listener: () => void) => () => void
  readonly said: (place: PullPlace, pull: PullAsk) => PullRead | undefined
  readonly see: (place: PullPlace, pull: PullAsk) => () => void
  readonly signedInAs: (gateway: string, account: number | null) => void
}

export const pullsKept = 50

type Watched = {
  readonly place: PullPlace
  readonly pull: PullAsk
  said: PullRead | undefined
  signIn: number
  viewers: number
  isReading: boolean
  lost: number
  nextAt: number
  stop: (() => void) | undefined
}

const keyOf = ({ gateway }: PullPlace, { repository, number }: PullAsk) =>
  JSON.stringify([gateway, repository.toLowerCase(), number])

export function createPullChecks({
  elapsed,
  after,
}: {
  readonly elapsed: () => number
  readonly after: (ms: number, run: () => void) => () => void
}): PullChecks {
  const watched = new Map<string, Watched>()
  const accounts = new Map<string, number | null>()
  const listeners = new Set<() => void>()
  const tell = () => listeners.forEach((listener) => listener())

  const unschedule = (one: Watched) => {
    one.stop?.()
    one.stop = undefined
  }

  const schedule = (one: Watched) => {
    unschedule(one)
    if (one.viewers === 0 || one.isReading || one.nextAt === Infinity) return
    one.stop = after(Math.max(0, one.nextAt - elapsed()), () => {
      one.stop = undefined
      void read(one)
    })
  }

  const read = async (one: Watched) => {
    const { signIn } = one
    const startedAt = elapsed()
    one.isReading = true
    const answer = await one.place.read(one.pull).catch((cause: unknown) => {
      console.warn("A pull request’s checks were not read", cause)
      return undefined
    })
    one.isReading = false
    if (one.signIn !== signIn) {
      one.nextAt = elapsed()
      return schedule(one)
    }
    if (!answer) {
      const wait = pullFreshMs.retry * 2 ** one.lost
      one.lost += 1
      one.nextAt = startedAt + Math.min(wait, pullFreshMs.settled)
      return schedule(one)
    }
    const isAway = answer.kind === "trouble" && answer.why === "unreachable"
    if (!isAway || one.said?.kind !== "read") one.said = answer
    one.lost = 0
    one.nextAt = startedAt + (readAgainMs(answer) ?? Infinity)
    schedule(one)
    tell()
  }

  const watch = (place: PullPlace, pull: PullAsk): Watched => {
    const key = keyOf(place, pull)
    const held = watched.get(key)
    const one: Watched = held ?? {
      place,
      pull,
      said: undefined,
      signIn: 0,
      viewers: 0,
      isReading: false,
      lost: 0,
      nextAt: -Infinity,
      stop: undefined,
    }
    watched.delete(key)
    watched.set(key, one)
    for (const [oldest, { viewers, isReading }] of watched) {
      if (watched.size <= pullsKept) break
      if (viewers === 0 && !isReading && oldest !== key) watched.delete(oldest)
    }
    return one
  }

  return {
    subscribe: (listener) => {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    said: (place, pull) => watched.get(keyOf(place, pull))?.said,
    see: (place, pull) => {
      const one = watch(place, pull)
      if (one.viewers === 0 && one.nextAt === Infinity) one.nextAt = elapsed()
      one.viewers += 1
      if (one.stop === undefined) schedule(one)
      let isSeen = true
      return () => {
        if (!isSeen) return
        isSeen = false
        one.viewers -= 1
        if (one.viewers === 0) unschedule(one)
      }
    },
    signedInAs: (gateway, account) => {
      if (accounts.has(gateway) && accounts.get(gateway) === account) return
      accounts.set(gateway, account)
      for (const one of watched.values()) {
        if (one.place.gateway !== gateway) continue
        one.signIn += 1
        one.said = undefined
        one.nextAt = elapsed()
        schedule(one)
      }
      tell()
    },
  }
}
