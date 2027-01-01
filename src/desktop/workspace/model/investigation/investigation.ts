export const investigationFormat = "nessa.investigation/1"

export const investigationLimits = {
  bytes: 512 * 1024,
  claims: 24,
  evidence: 8,
  items: 12,
  rows: 12,
  cells: 60,
  line: 240,
  text: 600,
  quote: 1_000,
  label: 120,
  claimId: 40,
  path: 4_096,
  url: 2_000,
  linesAround: 2,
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

const most = investigationLimits

const words =
  (longest: number) =>
  (value: unknown): string => {
    if (typeof value !== "string" || value.trim() === "") throw new Unreadable()
    if (value.length > longest && [...value].length > longest) throw new Unreadable()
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
  const url = words(most.url)(value)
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
    before: several(field(from, "before"), most.linesAround, line),
    hit: line(field(from, "hit")),
    after: several(field(from, "after"), most.linesAround, line),
  }
}

function evidenceOf(value: unknown): Evidence {
  const from = fields(value)
  const kind = oneOf(evidenceKinds, field(from, "kind"))
  return {
    kind,
    text: words(kind === "said" ? most.text : most.quote)(field(from, "text")),
    ...maybe(from, "path", words(most.path)),
    ...maybe(from, "url", webLink),
    ...maybe(from, "shows", words(most.text)),
    ...maybe(from, "lookedUp", (looked) => {
      const at = fields(looked)
      return { lines: count(field(at, "lines")), ...maybe(at, "found", foundOf) }
    }),
  }
}

const evidenceIn = (from: Fields) =>
  several(field(from, "evidence"), most.evidence, evidenceOf)

function claimOf(value: unknown): Claim {
  const from = fields(value)
  return {
    id: words(most.claimId)(field(from, "id")),
    say: words(most.line)(field(from, "say")),
    becauseOf: several(field(from, "becauseOf"), most.claims, words(most.claimId)),
    ...maybe(from, "tie", (tie) => oneOf(ties, tie)),
    ...maybe(from, "tieNote", words(most.text)),
    evidence: evidenceIn(from),
  }
}

function historyOf(value: unknown): History {
  const from = fields(value)
  return {
    title: words(most.label)(field(from, "title")),
    rows: several(field(from, "rows"), most.rows, (row) => {
      const at = fields(row)
      return {
        name: words(most.label)(field(at, "name")),
        cells: several(field(at, "cells"), most.cells, (cell) => {
          const of = fields(cell)
          return {
            went: oneOf(wents, field(of, "went")),
            label: words(most.label)(field(of, "label")),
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
  const { items } = most
  const claims = several(field(from, "claims"), most.claims, claimOf)
  if (new Set(claims.map((claim) => claim.id)).size !== claims.length)
    throw new Unreadable()
  return {
    question: words(most.line)(field(from, "question")),
    state: oneOf(states, field(from, "state")),
    ...maybe(from, "now", words(most.line)),
    ...maybe(from, "answer", words(most.line)),
    ...maybe(from, "summary", words(most.text)),
    ...maybe(from, "since", words(most.label)),
    ...maybe(from, "history", historyOf),
    claims,
    ruledOut: several(field(from, "ruledOut"), items, (item) => {
      const at = fields(item)
      return {
        say: words(most.line)(field(at, "say")),
        why: words(most.text)(field(at, "why")),
        evidence: evidenceIn(at),
      }
    }),
    ideas: several(field(from, "ideas"), items, (item) => {
      const at = fields(item)
      return {
        say: words(most.line)(field(at, "say")),
        ...maybe(at, "wouldSettle", words(most.text)),
        evidence: evidenceIn(at),
      }
    }),
    notSeen: several(field(from, "notSeen"), items, (item) => {
      const at = fields(item)
      return {
        what: words(most.line)(field(at, "what")),
        why: oneOf(unseens, field(at, "why")),
        ...maybe(at, "matters", words(most.text)),
      }
    }),
    looseEnds: several(field(from, "looseEnds"), items, words(most.text)),
    ...maybe(from, "next", (next) => {
      const at = fields(next)
      return {
        do: words(most.text)(field(at, "do")),
        touches: oneOf(touches, field(at, "touches")),
      }
    }),
    ...maybe(from, "tried", (tried) => {
      const at = fields(tried)
      return { say: words(most.text)(field(at, "say")), held: flag(field(at, "held")) }
    }),
    ...maybe(from, "secondLook", (second) => ({
      corrections: several(field(fields(second), "corrections"), items, (item) => {
        const at = fields(item)
        return {
          before: words(most.text)(field(at, "before")),
          why: words(most.text)(field(at, "why")),
          ...maybe(at, "claim", words(most.claimId)),
        }
      }),
    })),
    improve: several(field(from, "improve"), items, (item) => {
      const at = fields(item)
      return {
        say: words(most.text)(field(at, "say")),
        helps: oneOf(helps, field(at, "helps")),
      }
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
