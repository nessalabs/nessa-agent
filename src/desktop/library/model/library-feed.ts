import { libraryKinds } from "../../workspace/model/artifact-library"
import type {
  LibraryAsk,
  LibraryCursor,
  LibraryKind,
  LibraryPage,
  LibraryRefusal,
  LibrarySort,
} from "../../workspace/model/artifact-library"
import type { LibraryQuestion } from "./library-ask"
import { everything } from "./library-ask"
import { placeOf, rowKey, type LibraryRow } from "./library-row"

export type { LibraryPage, LibraryRefusal }

export interface LibraryTarget {
  readonly gatewayId: string
  readonly ask: LibraryAsk | null
  readonly kept?: readonly LibraryRow[]
}

export type GatewayKinds = "pending" | "unknown" | readonly LibraryKind[]

export type GatewayApps = "pending" | "unknown" | readonly string[]

export interface GatewayFeed {
  readonly gatewayId: string
  readonly kinds: GatewayKinds
  readonly apps: GatewayApps
  readonly ask: LibraryAsk | null
  readonly waiting: readonly LibraryRow[]
  readonly next: LibraryCursor | "first" | null
  readonly loading: boolean
  readonly whole: boolean
  readonly refused: LibraryRefusal | null
}

export interface LibraryFeed {
  readonly asked: number
  readonly question: LibraryQuestion
  readonly gateways: readonly GatewayFeed[]
  readonly shown: readonly LibraryRow[]
  readonly held: readonly LibraryRow[] | null
  readonly wanted: number
  readonly kinds: readonly LibraryKind[] | null
  readonly apps: readonly string[] | null
}

export type LibraryFeedEvent =
  | {
      readonly type: "asked"
      readonly question: LibraryQuestion
      readonly gateways: readonly LibraryTarget[]
      readonly keep: boolean
    }
  | { readonly type: "fetching"; readonly asked: number; readonly gatewayId: string }
  | {
      readonly type: "answered"
      readonly asked: number
      readonly gatewayId: string
      readonly page: LibraryPage
    }
  | {
      readonly type: "refused"
      readonly asked: number
      readonly gatewayId: string
      readonly refusal: LibraryRefusal
    }
  | { readonly type: "wantMore"; readonly rows: number }

export const noFeed: LibraryFeed = {
  asked: 0,
  question: everything,
  gateways: [],
  shown: [],
  held: null,
  wanted: 0,
  kinds: [],
  apps: [],
}

function fresh({ gatewayId, ask, kept = [] }: LibraryTarget): GatewayFeed {
  const kindsKept = [...new Set(kept.map(({ kind }) => kind))]
  return {
    gatewayId,
    kinds: ask === null ? kindsKept : "pending",
    apps: ask === null ? [] : "pending",
    ask,
    waiting: ask === null ? kept : [],
    next: ask === null ? null : "first",
    loading: false,
    whole: true,
    refused: null,
  }
}

function done(gateway: GatewayFeed): boolean {
  return gateway.next === null || gateway.refused !== null
}

function ready(gateway: GatewayFeed): boolean {
  return gateway.waiting.length > 0 || (done(gateway) && !gateway.loading)
}

function drawn(
  gateways: readonly GatewayFeed[],
  shown: readonly LibraryRow[],
  sort: LibrarySort,
): { gateways: readonly GatewayFeed[]; shown: readonly LibraryRow[] } {
  let current = gateways
  const added: LibraryRow[] = []
  while (current.every(ready)) {
    let pick = -1
    current.forEach((gateway, at) => {
      const head = gateway.waiting[0]
      if (head === undefined) return
      const best = pick < 0 ? undefined : current[pick]?.waiting[0]
      if (best === undefined || placeOf(head, sort) > placeOf(best, sort)) pick = at
    })
    if (pick < 0) break
    const from = current[pick] as GatewayFeed
    added.push(from.waiting[0] as LibraryRow)
    current = current.map((gateway, at) =>
      at === pick ? { ...gateway, waiting: gateway.waiting.slice(1) } : gateway,
    )
  }
  return added.length === 0
    ? { gateways: current, shown }
    : { gateways: current, shown: [...shown, ...added] }
}

function caughtUp(
  gateways: readonly GatewayFeed[],
  drawnRows: number,
  held: readonly LibraryRow[],
): boolean {
  if (
    gateways.some(
      ({ next, refused }) =>
        refused === "stale-cursor" || (next === "first" && refused === null),
    )
  )
    return false
  return (
    drawnRows >= held.length ||
    gateways.every((gateway) => done(gateway) && gateway.waiting.length === 0)
  )
}

function settled(state: LibraryFeed): LibraryFeed {
  const kinds = kindsOf(state.gateways)
  const apps = appsOf(state.gateways)
  const next = drawn(state.gateways, state.shown, state.question.sort)
  const { held } = state
  return {
    ...state,
    gateways: next.gateways,
    shown: next.shown,
    held: held !== null && caughtUp(next.gateways, next.shown.length, held) ? null : held,
    kinds: kinds === undefined ? state.kinds : kinds,
    apps: apps === undefined ? state.apps : apps,
  }
}

function kindsOf(
  gateways: readonly GatewayFeed[],
): readonly LibraryKind[] | null | undefined {
  if (gateways.some((gateway) => gateway.kinds === "pending")) return undefined
  if (gateways.some((gateway) => gateway.kinds === "unknown")) return null
  return libraryKinds.filter((kind) =>
    gateways.some(
      (gateway) => Array.isArray(gateway.kinds) && gateway.kinds.includes(kind),
    ),
  )
}

function appsOf(gateways: readonly GatewayFeed[]): readonly string[] | null | undefined {
  if (gateways.some((gateway) => gateway.apps === "pending")) return undefined
  if (gateways.some((gateway) => gateway.apps === "unknown")) return null
  const apps = new Set(
    gateways.flatMap((gateway) => (typeof gateway.apps === "string" ? [] : gateway.apps)),
  )
  return [...apps].sort()
}

function at(state: LibraryFeed, gatewayId: string): number {
  return state.gateways.findIndex((gateway) => gateway.gatewayId === gatewayId)
}

function unseen(state: LibraryFeed, rows: readonly LibraryRow[]): readonly LibraryRow[] {
  const seen = new Set([
    ...state.shown.map(rowKey),
    ...state.gateways.flatMap((each) => each.waiting.map(rowKey)),
  ])
  return rows.filter((row) => {
    const key = rowKey(row)
    if (seen.has(key)) return false
    seen.add(key)
    return true
  })
}

function lastHeard(
  state: LibraryFeed,
  gatewayId: string,
  refusal: LibraryRefusal,
): readonly LibraryRow[] {
  if (state.held === null || refusal === "not_allowed" || refusal === "stale-cursor")
    return []
  return unseen(
    state,
    state.held.filter((row) => row.gatewayId === gatewayId),
  )
}

function replaced(
  state: LibraryFeed,
  index: number,
  gateway: GatewayFeed,
): readonly GatewayFeed[] {
  return state.gateways.map((each, i) => (i === index ? gateway : each))
}

export function stepLibraryFeed(
  state: LibraryFeed,
  event: LibraryFeedEvent,
): LibraryFeed {
  switch (event.type) {
    case "asked":
      return settled({
        asked: state.asked + 1,
        question: event.question,
        gateways: event.gateways.map(fresh),
        shown: [],
        held: event.keep ? (state.held ?? state.shown) : null,
        wanted: event.keep ? Math.max(state.wanted, 1) : 1,
        kinds: state.kinds,
        apps: state.apps,
      })
    case "fetching": {
      const index = at(state, event.gatewayId)
      const gateway = state.gateways[index]
      if (event.asked !== state.asked || !gateway || gateway.loading || done(gateway))
        return state
      return { ...state, gateways: replaced(state, index, { ...gateway, loading: true }) }
    }
    case "answered": {
      const index = at(state, event.gatewayId)
      const gateway = state.gateways[index]
      if (event.asked !== state.asked || !gateway || !gateway.loading) return state
      const rows = unseen(
        state,
        event.page.rows.map((row) => ({ ...row, gatewayId: gateway.gatewayId })),
      )
      return settled({
        ...state,
        gateways: replaced(state, index, {
          ...gateway,
          kinds:
            gateway.kinds === "pending" ? (event.page.kinds ?? "unknown") : gateway.kinds,
          apps:
            gateway.apps === "pending" ? (event.page.apps ?? "unknown") : gateway.apps,
          waiting: [...gateway.waiting, ...rows],
          next: event.page.next ?? null,
          loading: false,
          whole: gateway.whole && event.page.whole,
        }),
      })
    }
    case "refused": {
      const index = at(state, event.gatewayId)
      const gateway = state.gateways[index]
      if (event.asked !== state.asked || !gateway || !gateway.loading) return state
      return settled({
        ...state,
        gateways: replaced(state, index, {
          ...gateway,
          kinds: gateway.kinds === "pending" ? [] : gateway.kinds,
          apps: gateway.apps === "pending" ? [] : gateway.apps,
          waiting: [
            ...gateway.waiting,
            ...lastHeard(state, event.gatewayId, event.refusal),
          ],
          loading: false,
          refused: event.refusal,
        }),
      })
    }
    case "wantMore": {
      const wanted = Math.max(state.wanted, rowsDrawn(state).length + event.rows)
      return wanted === state.wanted ? state : { ...state, wanted }
    }
  }
}

export function toFetch(state: LibraryFeed): readonly GatewayFeed[] {
  const wanted = Math.max(state.wanted, state.held?.length ?? 0)
  return state.gateways.filter(
    (gateway) =>
      !gateway.loading &&
      !done(gateway) &&
      gateway.waiting.length === 0 &&
      (gateway.next === "first" || state.shown.length < wanted),
  )
}

export function requestOf(gateway: GatewayFeed): LibraryAsk | null {
  if (gateway.ask === null || gateway.next === null) return null
  return gateway.next === "first" ? gateway.ask : { ...gateway.ask, cursor: gateway.next }
}

export function rowsDrawn(state: LibraryFeed): readonly LibraryRow[] {
  return state.held ?? state.shown
}

export function hasMore(state: LibraryFeed): boolean {
  return state.gateways.some((gateway) => !done(gateway) || gateway.waiting.length > 0)
}

export function reading(state: LibraryFeed): boolean {
  return (
    state.held !== null ||
    state.gateways.some((gateway) => gateway.next === "first" && gateway.refused === null)
  )
}

export function stillAdding(state: LibraryFeed): boolean {
  return state.gateways.some(
    (gateway) => gateway.refused === null && gateway.next !== "first" && !gateway.whole,
  )
}

export function refusedGateways(state: LibraryFeed): readonly GatewayFeed[] {
  return state.gateways.filter(
    (gateway) => gateway.refused !== null && gateway.refused !== "stale-cursor",
  )
}

export function staleCursor(state: LibraryFeed): boolean {
  return state.gateways.some((gateway) => gateway.refused === "stale-cursor")
}
