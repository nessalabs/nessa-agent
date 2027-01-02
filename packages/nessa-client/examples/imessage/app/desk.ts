import type { MessageEntry, MessagesAccess, MessageTalk, NessaPage } from "@nessa/client"

import { isAbout } from "./words"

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

export interface Found {
  readonly words: string
  readonly kind: "looking" | "failed" | "found"
  readonly talks: readonly MessageTalk[]
  readonly complete: boolean
}

export interface DeskState {
  readonly shown: Shown
  readonly found?: Found
  readonly open?: {
    readonly talkId: string
    readonly talk?: MessageTalk
    readonly reading: Reading
  }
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
  let wanted = ""
  let ask = 0
  let searching = false

  const now = (next: DeskState) => {
    state = next
    for (const hear of hearers) hear()
  }
  const read = (talkId: string, reading: Reading) =>
    now({ ...state, open: { talkId, talk: talkOf(talkId), reading } })
  const talkOf = (talkId: string) => {
    const { shown, found, open } = state
    const listed = shown.kind === "talks" ? shown.talks : []
    const known = [...listed, ...(found?.talks ?? [])]
    return (
      known.find((one) => one.talkId === talkId) ??
      (open?.talkId === talkId ? open.talk : undefined)
    )
  }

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
    if (shown.kind === "talks" && wanted) seek(shown.talks)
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

  async function find() {
    if (searching) return
    searching = true
    let mine: number
    do {
      mine = ask
      const words = wanted
      const got = await messages
        .listTalks({ text: words, limit: 100 })
        .catch((cause: unknown) => {
          const refused = nessa.refusal(cause) ?? ""
          if (["messages_not_ready", "not_allowed"].includes(refused)) void load()
        })
      const { shown, found } = state
      if (shown.kind !== "talks" || !found || mine !== ask) continue
      now({
        ...state,
        found: got
          ? { words, kind: "found", talks: got.items, complete: got.complete }
          : { ...found, kind: "failed" },
      })
    } while (wanted && mine !== ask)
    searching = false
  }

  function seek(listed: readonly MessageTalk[]) {
    const { found } = state
    if (found?.words !== wanted) {
      const older = (found?.talks ?? []).filter(
        ({ talkId }) => !listed.some((one) => one.talkId === talkId),
      )
      const talks = [...listed, ...older].filter((one) => isAbout(one, wanted))
      now({ ...state, found: { words: wanted, kind: "looking", talks, complete: true } })
    }
    ask += 1
    void find()
  }

  function search(text: string) {
    const { shown } = state
    const words = text.trim()
    if (words === wanted) return
    wanted = words
    if (shown.kind !== "talks") return
    if (words) seek(shown.talks)
    else now({ ...state, found: undefined })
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
    showsNothing: () => state.shown.kind === "missing" || state.shown.kind === "failed",
    onChange: (hear: () => void) => {
      hearers.add(hear)
      return () => hearers.delete(hear)
    },
    load,
    search,
    open,
    earlier,
    leave: () => {
      turn += 1
      now({ shown: state.shown, found: state.found })
    },
  }
}
