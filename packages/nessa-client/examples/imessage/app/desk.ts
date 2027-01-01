import type { MessageEntry, MessagesAccess, MessageTalk, NessaPage } from "@nessa/client"

export type Shown =
  | { readonly kind: "looking" }
  | { readonly kind: "missing"; readonly access: MessagesAccess }
  | { readonly kind: "failed"; readonly code: string | undefined }
  | {
      readonly kind: "talks"
      readonly talks: readonly MessageTalk[]
      readonly complete: boolean
    }

export type Reading =
  | { readonly kind: "looking" }
  | { readonly kind: "failed" }
  | {
      readonly kind: "read"
      readonly entries: readonly MessageEntry[]
      readonly before?: string
      readonly more?: "looking" | "failed"
    }

export interface DeskState {
  readonly shown: Shown
  readonly open?: { readonly talkId: string; readonly reading: Reading }
}

export type Desk = ReturnType<typeof openDesk>

export function openDesk(nessa: {
  readonly client: {
    readonly messages: Pick<
      NessaPage["client"]["messages"],
      "getAccess" | "listTalks" | "list"
    >
  }
  readonly refusal: NessaPage["refusal"]
}) {
  const { messages } = nessa.client
  const hearers = new Set<() => void>()
  let state: DeskState = { shown: { kind: "looking" } }
  let look = 0
  let turn = 0

  const now = (next: DeskState) => {
    state = next
    for (const hear of hearers) hear()
  }
  const read = (talkId: string, reading: Reading) =>
    now({ ...state, open: { talkId, reading } })

  async function shownNow(): Promise<Shown> {
    try {
      const access = await messages.getAccess()
      if (access.missing) return { kind: "missing", access }
      const { items, complete } = await messages.listTalks({ limit: 100 })
      return { kind: "talks", talks: items, complete }
    } catch (cause) {
      return { kind: "failed", code: nessa.refusal(cause) }
    }
  }

  async function load() {
    const mine = ++look
    const shown = await shownNow()
    if (mine !== look) return
    if (shown.kind !== "talks") {
      if (JSON.stringify(shown) === JSON.stringify(state.shown)) return
      turn += 1
    }
    const opened = turn
    now(shown.kind === "talks" ? { ...state, shown } : { shown })
    if (opened === turn) await freshen(() => mine === look)
  }

  async function freshen(isNewest: () => boolean) {
    const talkId = state.open?.talkId
    if (talkId === undefined) return
    const mine = turn
    const got = await messages.list({ with: talkId, limit: 50 }).catch(() => undefined)
    const reading = state.open?.reading
    if (!got || !isNewest() || mine !== turn || reading?.kind !== "read") return
    const first = got.items[0]?.messageId
    const joinsAt = reading.entries.findIndex(({ messageId }) => messageId === first)
    read(
      talkId,
      joinsAt >= 0
        ? { ...reading, entries: [...reading.entries.slice(0, joinsAt), ...got.items] }
        : { kind: "read", entries: got.items, before: got.next },
    )
  }

  async function open(talkId: string) {
    const mine = ++turn
    read(talkId, { kind: "looking" })
    try {
      const { items, next } = await messages.list({ with: talkId, limit: 50 })
      if (mine === turn) read(talkId, { kind: "read", entries: items, before: next })
    } catch {
      if (mine === turn) read(talkId, { kind: "failed" })
    }
  }

  async function earlier() {
    const opened = state.open
    if (opened?.reading.kind !== "read") return
    const { entries, before, more } = opened.reading
    if (!before || more === "looking") return
    const mine = ++turn
    const { talkId } = opened
    read(talkId, { kind: "read", entries, before, more: "looking" })
    const waiting = () => {
      const reading = mine === turn ? state.open?.reading : undefined
      return reading?.kind === "read" && reading.before === before ? reading : undefined
    }
    try {
      const got = await messages.list({ with: talkId, before, limit: 50 })
      const reading = waiting()
      if (reading)
        read(talkId, {
          kind: "read",
          entries: [...got.items, ...reading.entries],
          before: got.next,
        })
    } catch {
      const reading = waiting()
      if (reading) read(talkId, { ...reading, more: "failed" })
    }
  }

  return {
    state: () => state,
    waitsForThePerson: () =>
      state.shown.kind === "missing" ||
      (state.shown.kind === "failed" && state.shown.code === "not_allowed"),
    onChange: (hear: () => void) => {
      hearers.add(hear)
      return () => hearers.delete(hear)
    },
    load,
    open,
    earlier,
    leave: () => {
      turn += 1
      now({ shown: state.shown })
    },
  }
}
