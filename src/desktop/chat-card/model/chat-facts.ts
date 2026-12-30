export interface ChatPull {
  readonly number: number
  readonly url: string
  readonly state: "open" | "draft" | "merged" | "closed"
  readonly review: "required" | "changes" | "approved"
  readonly checks: "pass" | "fail" | "pending"
  readonly runs: readonly {
    readonly name: string
    readonly status: "pass" | "fail" | "pending"
  }[]
  readonly checksComplete: boolean
  readonly mergeable: "ready" | "blocked" | "conflicts" | "checking"
}

export type ChatCode =
  | { readonly kind: "none" }
  | {
      readonly kind: "repository"
      readonly name: string
      readonly branch: string | null
      readonly github: string | null
      readonly files: number
      readonly additions: number
      readonly deletions: number
    }

export type PullAnswer =
  | { readonly kind: "found"; readonly pull: ChatPull }
  | { readonly kind: "none" }
  | { readonly kind: "signedOut" }

export interface ChatFacts {
  readonly read: number
  readonly signIn: number
  readonly reading: boolean
  readonly failed: boolean
  readonly settledAt: number | null
  readonly code: ChatCode | null
  readonly pull: PullAnswer | null
}

export interface FactsBook {
  readonly reads: number
  readonly signIn: number
  readonly chats: ReadonlyMap<string, ChatFacts>
}

export type FactsEvent =
  | { readonly kind: "asked"; readonly chat: string }
  | {
      readonly kind: "code"
      readonly chat: string
      readonly read: number
      readonly code: ChatCode
      readonly at: number
    }
  | {
      readonly kind: "pull"
      readonly chat: string
      readonly read: number
      readonly answer: PullAnswer
      readonly at: number
    }
  | {
      readonly kind: "failed"
      readonly chat: string
      readonly read: number
      readonly at: number
    }

export const chatsKept = 64

export const emptyBook: FactsBook = { reads: 0, signIn: 0, chats: new Map() }

const unread: ChatFacts = {
  read: 0,
  signIn: 0,
  reading: false,
  failed: false,
  settledAt: null,
  code: null,
  pull: null,
}

export function factsOf(book: FactsBook, chat: string): ChatFacts {
  return book.chats.get(chat) ?? unread
}

export function pullPlace(
  code: ChatCode | null,
): { readonly github: string; readonly branch: string } | null {
  return code?.kind === "repository" && code.github !== null && code.branch !== null
    ? { github: code.github, branch: code.branch }
    : null
}

function samePlace(a: ChatCode | null, b: ChatCode | null): boolean {
  const one = pullPlace(a)
  const other = pullPlace(b)
  return one?.github === other?.github && one?.branch === other?.branch
}

export function stepFacts(
  book: FactsBook,
  event: FactsEvent,
  kept: number = chatsKept,
): FactsBook {
  const held = factsOf(book, event.chat)
  if (event.kind === "asked") {
    const reads = book.reads + 1
    const chats = new Map(book.chats)
    chats.delete(event.chat)
    chats.set(event.chat, {
      ...held,
      read: reads,
      signIn: book.signIn,
      reading: true,
      failed: false,
    })
    for (const chat of chats.keys()) {
      if (chats.size <= kept) break
      chats.delete(chat)
    }
    return { ...book, reads, chats }
  }
  if (!held.reading || held.read !== event.read) return book
  const settled = { reading: false, settledAt: event.at } as const
  const write = (next: ChatFacts, chats = new Map(book.chats)): FactsBook => ({
    ...book,
    chats: chats.set(event.chat, next),
  })
  switch (event.kind) {
    case "code": {
      const pull = samePlace(held.code, event.code) ? held.pull : null
      const next = { ...held, code: event.code, pull }
      return write(pullPlace(event.code) === null ? { ...next, ...settled } : next)
    }
    case "failed":
      return write({ ...held, ...settled, failed: true })
    case "pull": {
      if (pullPlace(held.code) === null) return book
      if (held.signIn !== book.signIn)
        return write({ ...held, ...settled, pull: null, failed: true })
      if (event.answer.kind !== "signedOut")
        return write({ ...held, ...settled, pull: event.answer })
      const chats = new Map<string, ChatFacts>()
      for (const [chat, facts] of book.chats) chats.set(chat, { ...facts, pull: null })
      return {
        ...write({ ...held, ...settled, pull: event.answer }, chats),
        signIn: book.signIn + 1,
      }
    }
  }
}

export const freshMs = { settled: 60_000, moving: 15_000, retry: 5_000 } as const

function moving(answer: PullAnswer | null): boolean {
  if (answer?.kind !== "found") return false
  const { state, checks, mergeable } = answer.pull
  if (state !== "open" && state !== "draft") return false
  return checks === "pending" || mergeable === "checking"
}

export function wantsRead(facts: ChatFacts, now: number): boolean {
  if (facts.reading) return false
  if (facts.settledAt === null) return true
  const missing = facts.pull === null && pullPlace(facts.code) !== null
  const retry = facts.failed || missing || facts.pull?.kind === "signedOut"
  const fresh = retry
    ? freshMs.retry
    : moving(facts.pull)
      ? freshMs.moving
      : freshMs.settled
  return now - facts.settledAt >= fresh
}
