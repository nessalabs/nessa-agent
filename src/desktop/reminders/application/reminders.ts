import {
  answered,
  asked,
  nothingKnown,
  pictured,
  refused,
  shownReminders,
  type ReminderAsk,
  type ReminderChanges,
  type ReminderPicture,
  type Reminders,
} from "../model/reminders"

export type ReminderAnswer =
  | { readonly kind: "changed"; readonly revision: number }
  | { readonly kind: "refused"; readonly code: string }
  | { readonly kind: "unknown" }

export interface ReminderFollower {
  told(gatewayId: string, picture: ReminderPicture | null): void
}

export interface RemindersPort {
  follow(follower: ReminderFollower): void
  change(ask: ReminderAsk): Promise<ReminderAnswer>
}

export interface ReminderPlaces {
  runsOn(sessionId: string): { readonly gatewayId: string; readonly rawId: string }
  knownAs(gatewayId: string, rawId: string): string
  onMoved(listener: () => void): () => void
}

export interface RemindersOptions {
  readonly port: RemindersPort
  readonly places: ReminderPlaces
  readonly newId: () => string
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
  readonly notKept: (code: string | null) => void
}

export interface RemindersStore {
  view(): Reminders
  subscribe(listener: () => void): () => void
  offers(sessionId: string): boolean
  isAsking(sessionId: string): boolean
  set(sessionId: string, until: number | null): Promise<boolean>
  clear(sessionId: string): void
}

const triesAtMost = 4

export function createReminders(options: RemindersOptions): RemindersStore {
  const { port, places, newId } = options
  const listeners = new Set<() => void>()
  const sending = new Set<string>()
  const newest = new Map<string, object>()
  const settling = new Map<string, (isTaken: boolean) => void>()
  let state: ReminderChanges = nothingKnown
  let view: Reminders = new Map()
  let started = false

  const show = (next: ReminderChanges) => {
    state = next
    view = shownReminders(next, places.knownAs, places.runsOn)
    for (const listener of [...listeners]) listener()
  }
  const settle = (requestId: string, isTaken: boolean) => {
    const done = settling.get(requestId)
    settling.delete(requestId)
    done?.(isTaken)
  }
  const wait = (ms: number) => new Promise<void>((done) => options.after(ms, done))
  const asksUntilKnown = async (ask: ReminderAsk): Promise<ReminderAnswer> => {
    for (let tried = 1; ; tried++) {
      const answer = await port.change(ask)
      if (answer.kind !== "unknown" || tried === triesAtMost) return answer
      await wait(options.retryMs * tried)
    }
  }
  const send = async (gatewayId: string) => {
    if (sending.has(gatewayId)) return
    sending.add(gatewayId)
    for (;;) {
      const next = state.waiting.find(
        (each) => each.gatewayId === gatewayId && each.answeredAt === null,
      )
      if (!next) break
      const answer = await asksUntilKnown(next)
      if (answer.kind === "changed") {
        show(answered(state, next.requestId, answer.revision))
        settle(next.requestId, true)
      } else {
        show(refused(state, next.requestId))
        settle(next.requestId, false)
        options.notKept(answer.kind === "refused" ? answer.code : null)
      }
    }
    sending.delete(gatewayId)
  }
  const ask = (gatewayId: string, rawId: string, change: ReminderAsk["change"]) => {
    const requestId = newId()
    const taken = new Promise<boolean>((done) => settling.set(requestId, done))
    show(asked(state, { requestId, gatewayId, rawId, change }))
    void send(gatewayId)
    return taken
  }
  const clearWhereKept = (sessionId: string, except?: string) => {
    for (const [gatewayId, { items }] of state.kept) {
      if (gatewayId === except) continue
      const waiting = state.waiting.filter((each) => each.gatewayId === gatewayId)
      const ids = new Set([...items.keys(), ...waiting.map((each) => each.rawId)])
      for (const rawId of ids)
        if (places.knownAs(gatewayId, rawId) === sessionId)
          void ask(gatewayId, rawId, { kind: "clear" })
    }
  }

  return {
    view: () => view,
    subscribe(listener) {
      listeners.add(listener)
      if (!started) {
        started = true
        places.onMoved(() => show(state))
        port.follow({
          told(gatewayId, picture) {
            show(pictured(state, gatewayId, picture))
            if (picture) return
            const waiting = new Set(state.waiting.map((each) => each.requestId))
            for (const requestId of [...settling.keys()])
              if (!waiting.has(requestId)) settle(requestId, false)
          },
        })
      }
      return () => {
        listeners.delete(listener)
      }
    },
    offers: (sessionId) => state.kept.has(places.runsOn(sessionId).gatewayId),
    isAsking: (sessionId) =>
      state.waiting.some(
        (each) =>
          each.answeredAt === null &&
          places.knownAs(each.gatewayId, each.rawId) === sessionId,
      ),
    async set(sessionId, until) {
      const { gatewayId, rawId } = places.runsOn(sessionId)
      if (!state.kept.has(gatewayId)) return false
      const change = {}
      newest.set(sessionId, change)
      const isTaken = await ask(gatewayId, rawId, { kind: "set", until })
      if (newest.get(sessionId) !== change) return false
      newest.delete(sessionId)
      const stands = view.has(sessionId) && view.get(sessionId) === until
      if (!isTaken || !stands) return false
      clearWhereKept(sessionId, gatewayId)
      return true
    },
    clear(sessionId) {
      newest.delete(sessionId)
      clearWhereKept(sessionId)
    },
  }
}
