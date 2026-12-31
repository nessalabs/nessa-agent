import { pullFreshMs } from "../../../conversation"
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
      readonly whole: boolean
    }

export type PullAnswer =
  | { readonly kind: "found"; readonly pull: ChatPull }
  | { readonly kind: "none" }
  | { readonly kind: "signedOut" }

export interface ChatFacts {
  readonly read: number
  readonly gateway: string
  readonly signIn: number
  readonly reading: boolean
  readonly failed: boolean
  readonly settledAt: number | null
  readonly code: ChatCode | null
  readonly pull: PullAnswer | null
}

export interface GithubSignIn {
  readonly turn: number
  readonly account: number | "none" | "unknown"
}

export interface FactsBook {
  readonly reads: number
  readonly signIns: ReadonlyMap<string, GithubSignIn>
  readonly chats: ReadonlyMap<string, ChatFacts>
}

export type FactsEvent =
  | {
      readonly kind: "account"
      readonly gateway: string
      readonly account: number | "none"
    }
  | { readonly kind: "asked"; readonly chat: string; readonly gateway: string }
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

export const emptyBook: FactsBook = {
  reads: 0,
  signIns: new Map(),
  chats: new Map(),
}

const unread: ChatFacts = {
  read: 0,
  gateway: "",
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

const neverTold: GithubSignIn = { turn: 0, account: "unknown" }

const signInOf = (book: FactsBook, gateway: string) =>
  book.signIns.get(gateway) ?? neverTold

function changeAccount(
  book: FactsBook,
  gateway: string,
  account: GithubSignIn["account"],
): FactsBook {
  const known = signInOf(book, gateway)
  if (known.account === account) return book
  const chats = new Map(book.chats)
  for (const [chat, facts] of chats)
    if (facts.gateway === gateway && facts.pull !== null)
      chats.set(chat, { ...facts, pull: null, settledAt: null })
  const signIns = new Map(book.signIns)
  return {
    ...book,
    chats,
    signIns: signIns.set(gateway, { turn: known.turn + 1, account }),
  }
}

function answeredSignedIn(book: FactsBook, gateway: string): FactsBook {
  const known = signInOf(book, gateway)
  if (known.account !== "none") return book
  const signIns = new Map(book.signIns)
  return { ...book, signIns: signIns.set(gateway, { ...known, account: "unknown" }) }
}

function ask(book: FactsBook, chat: string, gateway: string, kept: number): FactsBook {
  const reads = book.reads + 1
  const held = factsOf(book, chat)
  const chats = new Map(book.chats)
  chats.delete(chat)
  chats.set(chat, {
    ...held,
    pull: held.gateway === gateway ? held.pull : null,
    read: reads,
    gateway,
    signIn: signInOf(book, gateway).turn,
    reading: true,
    failed: false,
  })
  for (const oldest of chats.keys()) {
    if (chats.size <= kept) break
    chats.delete(oldest)
  }
  return { ...book, reads, chats }
}

export function stepFacts(
  book: FactsBook,
  event: FactsEvent,
  kept: number = chatsKept,
): FactsBook {
  if (event.kind === "account") return changeAccount(book, event.gateway, event.account)
  if (event.kind === "asked") return ask(book, event.chat, event.gateway, kept)
  const held = factsOf(book, event.chat)
  if (!held.reading || held.read !== event.read) return book
  const settled = { reading: false, settledAt: event.at } as const
  const write = (next: ChatFacts, over = book): FactsBook => ({
    ...over,
    chats: new Map(over.chats).set(event.chat, next),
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
      if (held.signIn !== signInOf(book, held.gateway).turn)
        return write({ ...held, ...settled, pull: null, failed: true })
      const { answer } = event
      const over =
        answer.kind === "signedOut"
          ? changeAccount(book, held.gateway, "none")
          : answeredSignedIn(book, held.gateway)
      return write({ ...held, ...settled, pull: answer }, over)
    }
  }
}

export const freshMs = { ...pullFreshMs, retry: 5_000 } as const

function moving(answer: PullAnswer | null): boolean {
  if (answer?.kind !== "found") return false
  const { state, checks, mergeable } = answer.pull
  if (state !== "open" && state !== "draft") return false
  return checks === "pending" || mergeable === "checking"
}

export function wantsRead(facts: ChatFacts, gateway: string, now: number): boolean {
  if (facts.gateway !== gateway) return true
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
