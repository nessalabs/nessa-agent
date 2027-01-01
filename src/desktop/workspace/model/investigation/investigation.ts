export const investigationFormat = "nessa.investigation/1"

export const investigationLimits = {
  bytes: 512 * 1024,
  claims: 24,
  evidence: 8,
  items: 12,
  rows: 12,
  cells: 60,
} as const

const states = ["looking", "found", "likely", "several", "not_found"] as const
const evidenceKinds = ["quote", "absent", "said"] as const
const ties = ["tested", "read", "guess"] as const
const touches = ["nothing", "tests", "app", "production"] as const
const unseens = ["no_access", "not_kept", "not_looked_at"] as const
const helps = ["everywhere", "this_problem"] as const
const wents = ["ok", "bad", "none"] as const

export type InvestigationState = (typeof states)[number]
export type Tie = (typeof ties)[number]
export type Touches = (typeof touches)[number]
export type Unseen = (typeof unseens)[number]
export type Went = (typeof wents)[number]

export interface FoundWords {
  readonly line: number
  readonly times: number
  readonly before: readonly string[]
  readonly hit: string
  readonly after: readonly string[]
}

export interface Evidence {
  readonly kind: (typeof evidenceKinds)[number]
  readonly text: string
  readonly path?: string
  readonly url?: string
  readonly shows?: string
  readonly lookedUp?: { readonly lines: number; readonly found?: FoundWords }
}

export interface Claim {
  readonly id: string
  readonly say: string
  readonly becauseOf: readonly string[]
  readonly tie?: Tie
  readonly tieNote?: string
  readonly evidence: readonly Evidence[]
}

export interface RuledOut {
  readonly say: string
  readonly why: string
  readonly evidence: readonly Evidence[]
}

export interface Idea {
  readonly say: string
  readonly wouldSettle?: string
  readonly evidence: readonly Evidence[]
}

export interface HistoryCell {
  readonly went: Went
  readonly label: string
  readonly url?: string
}

export interface History {
  readonly title: string
  readonly rows: readonly {
    readonly name: string
    readonly cells: readonly HistoryCell[]
  }[]
}

export interface Correction {
  readonly before: string
  readonly why: string
  readonly claim?: string
}

export interface Investigation {
  readonly question: string
  readonly state: InvestigationState
  readonly now?: string
  readonly answer?: string
  readonly summary?: string
  readonly since?: string
  readonly history?: History
  readonly claims: readonly Claim[]
  readonly ruledOut: readonly RuledOut[]
  readonly ideas: readonly Idea[]
  readonly notSeen: readonly {
    readonly what: string
    readonly why: Unseen
    readonly matters?: string
  }[]
  readonly looseEnds: readonly string[]
  readonly next?: { readonly do: string; readonly touches: Touches }
  readonly tried?: { readonly say: string; readonly held: boolean }
  readonly secondLook?: { readonly corrections: readonly Correction[] }
  readonly improve: readonly {
    readonly say: string
    readonly helps: (typeof helps)[number]
  }[]
}

class Unreadable extends Error {}

type Fields = Readonly<Record<string, unknown>>

function fields(value: unknown): Fields {
  if (typeof value !== "object" || value === null || Array.isArray(value))
    throw new Unreadable()
  return value as Fields
}

function field(from: Fields, name: string): unknown {
  return Object.hasOwn(from, name) ? from[name] : undefined
}

function words(value: unknown): string {
  if (typeof value !== "string" || value.trim() === "") throw new Unreadable()
  return value
}

function line(value: unknown): string {
  if (typeof value !== "string") throw new Unreadable()
  return value
}

function count(value: unknown): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0)
    throw new Unreadable()
  return value
}

function flag(value: unknown): boolean {
  if (typeof value !== "boolean") throw new Unreadable()
  return value
}

function oneOf<T extends string>(among: readonly T[], value: unknown): T {
  const known = among.find((each) => each === value)
  if (known === undefined) throw new Unreadable()
  return known
}

function several<T>(value: unknown, most: number, read: (item: unknown) => T): T[] {
  if (value === undefined) return []
  if (!Array.isArray(value) || value.length > most) throw new Unreadable()
  return value.map(read)
}

function webLink(value: unknown): string {
  const url = words(value)
  if (!/^https?:\/\/\S+$/i.test(url)) throw new Unreadable()
  return url
}

function maybe<K extends string, T>(
  from: Fields,
  name: K,
  read: (value: unknown) => T,
): { readonly [key in K]?: T } {
  const value = field(from, name)
  return value === undefined ? {} : ({ [name]: read(value) } as { [key in K]: T })
}

function foundOf(value: unknown): FoundWords {
  const from = fields(value)
  return {
    line: count(field(from, "line")),
    times: count(field(from, "times")),
    before: several(field(from, "before"), 2, line),
    hit: line(field(from, "hit")),
    after: several(field(from, "after"), 2, line),
  }
}

function evidenceOf(value: unknown): Evidence {
  const from = fields(value)
  return {
    kind: oneOf(evidenceKinds, field(from, "kind")),
    text: words(field(from, "text")),
    ...maybe(from, "path", words),
    ...maybe(from, "url", webLink),
    ...maybe(from, "shows", words),
    ...maybe(from, "lookedUp", (looked) => {
      const at = fields(looked)
      return { lines: count(field(at, "lines")), ...maybe(at, "found", foundOf) }
    }),
  }
}

const evidenceIn = (from: Fields) =>
  several(field(from, "evidence"), investigationLimits.evidence, evidenceOf)

function claimOf(value: unknown): Claim {
  const from = fields(value)
  return {
    id: words(field(from, "id")),
    say: words(field(from, "say")),
    becauseOf: several(field(from, "becauseOf"), investigationLimits.claims, words),
    ...maybe(from, "tie", (tie) => oneOf(ties, tie)),
    ...maybe(from, "tieNote", words),
    evidence: evidenceIn(from),
  }
}

function historyOf(value: unknown): History {
  const from = fields(value)
  return {
    title: words(field(from, "title")),
    rows: several(field(from, "rows"), investigationLimits.rows, (row) => {
      const at = fields(row)
      return {
        name: words(field(at, "name")),
        cells: several(field(at, "cells"), investigationLimits.cells, (cell) => {
          const of = fields(cell)
          return {
            went: oneOf(wents, field(of, "went")),
            label: words(field(of, "label")),
            ...maybe(of, "url", webLink),
          }
        }),
      }
    }),
  }
}

function investigationOf(value: unknown): Investigation {
  const from = fields(value)
  if (field(from, "format") !== investigationFormat) throw new Unreadable()
  const { items } = investigationLimits
  const claims = several(field(from, "claims"), investigationLimits.claims, claimOf)
  if (new Set(claims.map((claim) => claim.id)).size !== claims.length)
    throw new Unreadable()
  return {
    question: words(field(from, "question")),
    state: oneOf(states, field(from, "state")),
    ...maybe(from, "now", words),
    ...maybe(from, "answer", words),
    ...maybe(from, "summary", words),
    ...maybe(from, "since", words),
    ...maybe(from, "history", historyOf),
    claims,
    ruledOut: several(field(from, "ruledOut"), items, (item) => {
      const at = fields(item)
      return {
        say: words(field(at, "say")),
        why: words(field(at, "why")),
        evidence: evidenceIn(at),
      }
    }),
    ideas: several(field(from, "ideas"), items, (item) => {
      const at = fields(item)
      return {
        say: words(field(at, "say")),
        ...maybe(at, "wouldSettle", words),
        evidence: evidenceIn(at),
      }
    }),
    notSeen: several(field(from, "notSeen"), items, (item) => {
      const at = fields(item)
      return {
        what: words(field(at, "what")),
        why: oneOf(unseens, field(at, "why")),
        ...maybe(at, "matters", words),
      }
    }),
    looseEnds: several(field(from, "looseEnds"), items, words),
    ...maybe(from, "next", (next) => {
      const at = fields(next)
      return { do: words(field(at, "do")), touches: oneOf(touches, field(at, "touches")) }
    }),
    ...maybe(from, "tried", (tried) => {
      const at = fields(tried)
      return { say: words(field(at, "say")), held: flag(field(at, "held")) }
    }),
    ...maybe(from, "secondLook", (second) => ({
      corrections: several(field(fields(second), "corrections"), items, (item) => {
        const at = fields(item)
        return {
          before: words(field(at, "before")),
          why: words(field(at, "why")),
          ...maybe(at, "claim", words),
        }
      }),
    })),
    improve: several(field(from, "improve"), items, (item) => {
      const at = fields(item)
      return { say: words(field(at, "say")), helps: oneOf(helps, field(at, "helps")) }
    }),
  }
}

export function readInvestigation(text: string): Investigation | undefined {
  if (text.length > investigationLimits.bytes) return undefined
  try {
    return investigationOf(JSON.parse(text))
  } catch {
    return undefined
  }
}
